//! Game command dispatch. Session commands, patient-state admission to an
//! action, and submitted choice validation have separate responsibilities.
//! Game::apply is still wrapped by the existing WASM persistence transaction.
use super::*;
use crate::options::OrderKind;

impl Game {
    pub fn apply(&mut self, a: &V) -> Result<(), String> {
        let kind = a["kind"].as_str().ok_or("缺少操作")?;
        self.last_feedback_events.clear();
        self.naiwa_events.clear();
        match kind {
            "view" => {}
            "reset" => *self = Self::default(),
            "settings" => self.apply_settings_action(a)?,
            "ack_naiwa_unlock" => self.naiwa_unlock_pending = false,
            "tutorial" => {
                self.tutorial = a["enabled"] == true;
                self.settings["tutorialPromptSeen"] = true.into();
            }
            "start" => self.apply_start_action(a)?,
            "next"
                if self.phase == "handoff"
                    && !self.early
                    && (self.mode == "endless" || self.level < self.unlocked) =>
            {
                self.apply_next_action(a)?;
            }
            "retry" if matches!(self.phase.as_str(), "handoff" | "fail") => self.begin(),
            _ if self.phase != "game" => return Err("请先开始值班".into()),
            "upgrade" => self.upgrade(a["skill"].as_str().ok_or("请选择技能")?)?,
            "finish" => self.apply_finish_action()?,
            "standby_until_event" => self.standby_until_event()?,
            "standby" => match a["minutes"].as_i64() {
                Some(n @ (15 | 30 | 60)) => self.advance(n as i32, true),
                _ => return Err("无效的待命时长".into()),
            },
            _ => self.apply_patient_action(kind, a)?,
        }
        Ok(())
    }

    fn apply_settings_action(&mut self, a: &V) -> Result<(), String> {
        let input = a["settings"].as_object().ok_or("设置格式错误")?;
        if input.get("patientFaceSkin").is_some_and(|v| v == "naiwa") && !self.naiwa_unlocked {
            return Err("奶蛙皮肤尚未解锁".into());
        }
        for (k, v) in input {
            let existing = &self.settings[k];
            let allowed_string = matches!(
                (k.as_str(), v.as_str()),
                ("windowMode", Some("windowed" | "fullscreen" | "borderless"))
                    | (
                        "resolution",
                        Some(
                            "1024x640"
                                | "1280x720"
                                | "1280x850"
                                | "1440x900"
                                | "1600x900"
                                | "1920x1080"
                        )
                    )
                    | ("plainLabGuide", Some("auto" | "on" | "off"))
                    | ("language", Some("zh-CN" | "en"))
                    | ("patientFaceSkin", Some("zhapi" | "pixel" | "naiwa"))
            );
            if existing.is_boolean() && v.is_boolean()
                || existing.is_number() && v.as_u64().is_some_and(|n| n <= 200)
                || allowed_string
            {
                self.settings[k] = v.clone();
            }
        }
        if self.phase == "game" && self.settings["hintsEnabled"] == true {
            self.used_hints = true;
            self.refresh_score();
        }
        Ok(())
    }

    fn apply_start_action(&mut self, a: &V) -> Result<(), String> {
        let mode = a["mode"].as_str().unwrap_or_default();
        let department = a["department"].as_str().unwrap_or_default();
        let level = a["level"].as_i64().unwrap_or(1);
        let valid_level = match mode {
            "campaign" => (1..=self.unlocked as i64).contains(&level),
            "endless" => level >= 1 && level <= i32::MAX as i64,
            _ => false,
        };
        if !valid_level
            || !playable(department)
            || !matches!(
                a["difficulty"].as_str(),
                Some("easy" | "normal" | "hard" | "hell")
            )
        {
            return Err("请选择有效的科室、难度、模式和班次".into());
        }
        self.department = department.into();
        self.mode = mode.into();
        self.difficulty = a["difficulty"].as_str().unwrap().into();
        self.level = level as i32;
        self.begin();
        Ok(())
    }

    fn apply_next_action(&mut self, a: &V) -> Result<(), String> {
        // Reject the terminal endless-mode level before changing department or
        // any other shift state. Never let i32::MAX wrap into an invalid save.
        let next_level = self.level.checked_add(1)
            .filter(|&level| level >= 1)
            .ok_or("已达到班次上限，无法开始下一班")?;
        let mut same_department = true;
        if self.mode == "endless" {
            if let Some(dept) = a["department"].as_str() {
                if !playable(dept) {
                    return Err("请选择有效的科室".into());
                }
                same_department = dept == self.department;
                self.department = dept.into();
            }
        }
        self.level = next_level;
        self.used_hints = self.settings["hintsEnabled"] == true;
        self.tutorial = false;
        if same_department {
            self.continue_shift()
        } else {
            self.start_shift()
        }
        Ok(())
    }

    fn apply_finish_action(&mut self) -> Result<(), String> {
        if self
            .patients
            .iter()
            .any(|p| p.pending_referral.is_some() || p.referral_returning)
        {
            return Err("还有转介患者尚未返回床位，不能离岗".into());
        }
        if self.patients.iter().any(|p| p.ward_plan_due_at > 0) {
            return Err("还有留观处置正在执行，完成后才能离岗".into());
        }
        self.finish(true);
        Ok(())
    }

    fn apply_patient_action(&mut self, kind: &str, a: &V) -> Result<(), String> {
        // Expired deadlines settle at the current clock before even inspecting
        // a requested patient. That successful terminal action is not a rejection.
        if self.expire_current_critical_deadlines() {
            if self.phase == "game" {
                self.assign_waiting();
                if self.now >= self.end {
                    self.register_exam_followthrough();
                    self.finish_empty_overtime();
                }
            }
            return Ok(());
        }

        let i = a["i"].as_u64().ok_or("请选择患者")? as usize;
        let p = self.patients.get(i).ok_or("患者不存在")?;
        if let Some(block) = self.patient_action_block(i, p, kind) {
            return Err(block.message().into());
        }
        if kind == "insight" {
            return self.use_insight(i);
        }

        let mut choices = ids(a, "choices");
        if let Some(order) = OrderKind::from_action(kind) {
            order.canonicalize(&mut choices);
            self.validate_order_choices(p, order, &choices)?;
        }

        // Diagnosis can advance through handoff: retain this visit's identity
        // before clinical treatment may change the clock or chart state.
        let identity = (p.case, p.variant);
        self.clinical(i, kind, choices)?;
        if kind == "diagnosis" {
            let (case, variant) = identity;
            let mut id = all_cases()[case]["id"].as_str().unwrap().to_owned();
            if variant > 0 {
                id.push_str(&format!("__v{variant}"));
            }
            let seen = self.variants.entry(case).or_default();
            if !seen.contains(&id) {
                seen.push(id);
            }
        }
        Ok(())
    }
}
