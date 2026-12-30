//! Surgical preparation/initiation and due-time completion.
//! Outcomes, previous treatment credit and failed-operation rescues retain the original rules.
use super::*;

impl Game {
    pub(super) fn schedule_surgery(&mut self, i: usize, choices: Vec<String>) -> Result<ClinicalEffect, String> {
        let prep_minutes = self.minutes(SURGERY_PREP_BASE_MINUTES);
        let p = &mut self.patients[i];
        let c = p.data();
        if !p.critical && !p.slot.starts_with("wd-") {
            return Err("请先收治入院".into());
        }
        let id = single_choice(&choices)?;
        if has_specialty(c) && !surgery_choices(c).iter().any(|s| s["id"] == id) {
            return Err("本病例未开放该手术".into());
        }
        let s = all_surgeries()
            .iter()
            .find(|s| s["id"] == id)
            .ok_or("术式不可用")?;
        let duration = number(&s["durationMin"]).max(15);
        p.clear_feedback(ClinicalFeedbackKind::Surgery);
        p.surgery_id = id.into();
        if surgery_plan(c).is_null() {
            self.doctor.surgery(&mut self.coins, self.now, p);
        }
        // 医生只在术前准备阶段耗时，手术本身与其他患者的诊疗并行。
        p.surgery_prep_until = self.now.saturating_add(prep_minutes);
        p.surgery_until = p.surgery_prep_until.saturating_add(duration);
        p.surgery_preparing = true;
        self.advance(SURGERY_PREP_BASE_MINUTES, false);
        Ok(ClinicalEffect::Immediate)
    }

    pub(crate) fn settle_surgery(&mut self, i: usize) {
        let windows = self.critical_windows();
        let p = &mut self.patients[i];
        if self.phase != "game" || p.surgery_until == 0 || p.surgery_preparing || self.now < p.surgery_until {
            return;
        }
        p.surgery_until = 0;
        p.surgery_preparing = false;
        if p.status == "deceased" {
            p.surgery_id.clear();
            return;
        }
        let plan = surgery_plan(p.data());
        let operation = all_surgeries()
            .iter()
            .find(|s| s["id"] == p.surgery_id)
            .and_then(|s| s["displayName"].as_str())
            .unwrap_or(&p.surgery_id).to_owned();
        let (kind, summary) = if p.surgery_done {
            self.stats.redundant_surgeries += 1;
            p.complexity = (p.complexity - 6).max(-100);
            p.severity = tier(p.complexity);
            ("redundant", format!("{operation} 重复手术（基础分 -30）"))
        } else if plan["correctId"] == p.surgery_id {
            self.stats.successful_surgeries += 1;
            self.doctor.settle_diagnosis(&mut self.coins, self.now, true);
            self.stats.wrong_surgeries = (self.stats.wrong_surgeries - p.shift_wrong_surgeries).max(0);
            let offset = if p.shift_wrong_surgeries > 0 {
                "，已抵消此前手术失误扣分"
            } else {
                ""
            };
            p.wrong_surgeries = 0;
            p.shift_wrong_surgeries = 0;
            p.surgery_done = true;
            if p.first_treatment_credit.is_some() && !p.data()["wardPlan"].is_object() && p.outcome != "improved" {
                // Correcting the operation remains a valid alternative rescue.
                p.outcome = "improved".into();
                p.treatment_tier = "surgical_rescue".into();
                p.drugs.clear();
                p.devices.clear();
                p.drugs_confirmed = false;
                p.devices_confirmed = false;
            }
            p.complexity = (p.complexity + 35).min(-10);
            p.severity = tier(p.complexity);
            if p.critical && !p.stabilized {
                self.stats.stabilized += 1;
            }
            p.stabilized = true;
            p.unstable = false;
            p.prevented = true;
            p.countdown = 0;
            p.face = format!("F{}", p.severity);
            (
                "success",
                format!("{operation} 术式得当，病情明显好转（基础分 +50{offset}）"),
            )
        } else {
            self.stats.wrong_surgeries += 1;
            p.wrong_surgeries += 1;
            p.shift_wrong_surgeries += 1;
            if p.stabilized || p.outcome == "improved" {
                p.reopen_credited_treatment();
            }
            p.complexity = (p.complexity - 16).max(-100);
            p.severity = tier(p.complexity).max(p.severity + 1).min(5);
            if p.critical {
                // Only a previously stabilized patient with a stopped clock starts
                // a new period. A wrong surgery must never lengthen a live countdown.
                if p.stabilized && p.countdown == 0 {
                    p.begin_critical_episode(windows.for_case(p.data()));
                }
                let cd = p.countdown;
                p.countdown = cd.min(cd.saturating_sub(15).max(15));
            }
            p.stabilized = false;
            p.unstable = true;
            p.face = format!("F{}", p.severity);
            if plan.is_null() {
                (
                    "unindicated",
                    format!("{operation} 无手术指征过度手术，术后病情加重（基础分 -60）"),
                )
            } else {
                (
                    "wrong",
                    format!("{operation} 术式不当，术后病情恶化（基础分 -60，可重新预约补救）"),
                )
            }
        };
        let completed = format!("{:02}:{:02}", self.now / 60 % 24, self.now % 60);
        // 病历保留每次结算结果。后续预约会覆盖当前术式，旧记录仍需显示原术式和完成时刻。
        p.surgery_history.push(json!({
            "surgeryId":p.surgery_id, "displayName":operation, "summary":summary,
            "kind":kind,"outcome":kind,
            "completedAt":completed,"earlyAtHandoff":false
        }));
        if kind == "success" {
            p.clear_feedback(ClinicalFeedbackKind::Surgery);
            self.naiwa_cue("laugh", i);
            self.emit("surgery_ok", Some(i), summary);
        } else {
            self.emit_clinical_feedback(i, ClinicalFeedbackKind::Surgery, summary, None, "surgery_warn");
        }
        self.refresh_rating();
    }
}
