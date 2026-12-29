use super::*;

mod patient_transition;
mod services;
mod placement;
mod timeline;
mod arrivals;
mod monitoring;
mod rating;

impl Game {
    fn night(&self) -> bool {
        self.level % 2 == 0
    }
    pub(crate) fn start_shift(&mut self) {
        self.open_shift(Vec::new());
    }

    pub(crate) fn continue_shift(&mut self) {
        // Normal handoff carries every eligible reassessment or in-progress surgery.
        // Retry and a fresh start still call start_shift and carry nothing.
        let handoff = self
            .patients
            .iter()
            .filter(|p| p.data()["department"] == self.department && p.can_carry())
            .cloned()
            .collect();
        self.open_shift(handoff);
    }

    fn open_shift(&mut self, handoff: Vec<Patient>) {
        // An abandoned shift with no successful treatment keeps its paid
        // exam count across retries, including starts from the main menu.
        if (self.phase == "handoff" && !self.early) || self.stats.correct_treatments > 0 {
            self.paid_physicals = 0;
        }
        self.physical_count = 0;
        self.phase = "game".into();
        (self.now, self.end) = if self.night() {
            (1020, 1920)
        } else {
            (480, 1020)
        };
        self.stats = Stats::default();
        self.rest_minutes = 0;
        // 按 1 周 = 7 班（第 1、8 班开始）重置医生四项数值；过劳失败后重试也重置以避免死循环。
        if self.level <= 1 || (self.level - 1) % 7 == 0 || self.doctor.exhausted() {
            self.doctor = doctor::Doctor::default();
        } else {
            self.doctor.clear_ledger();
        }
        self.rating = 100;
        self.rating_clamp_offset = 0;
        self.score = 0;
        self.stars = 0;
        self.overtime = false;
        self.overtime_settled = false;
        self.exam_overtime = false;
        self.early = false;
        self.notices.clear();
        self.notice_log.clear();
        self.diag_streak = 0;
        self.tx_streak = 0;
        self.last_feedback_events.clear();
        self.next_notice_id = 0;
        self.patients.clear();
        // 每班只抽一次，读档或频繁操作不会提高危重概率；夜班危重概率高于白班。
        let critical_chance = if self.night() { 0.55 } else { 0.35 };
        self.critical_enabled = self.department != "psychiatry"
            || (!self.easy() && rand::thread_rng().gen_bool(critical_chance));
        let count = if self.night() || self.difficulty_percent() > 100 {
            3
        } else {
            2
        };
        for mut p in handoff {
            // Shift counters reset, but leave the patient's clinical history
            // and completed visit's credit intact.
            p.prior_shift_correct_diagnosis |= p.correct == Some(true);
            p.current_shift_diagnosis = None;
            p.shift_wrong_surgeries = 0;
            let surgery_handoff = p.surgery_until > 0 && !p.surgery_id.is_empty();
            p.critical_handoff = (surgery_handoff && p.critical).then(|| CriticalHandoff {
                from_level: self.level - 1,
                surgery_id: p.surgery_id.clone(),
            });
            if !surgery_handoff {
                // 首诊和监护已结算，保留回报与访谈，不再占用新班危重名额。
                p.carried = true;
                p.prior_success = true;
                p.critical = false;
                p.countdown = 0;
            } else {
                // An unresolved operation is not itself a completed first treatment.
                p.prior_success |= p.first_treatment_credit.is_some() || p.outcome == "improved";
                p.carried |= p.prior_success;
            }
            p.resume_service_handoff(self.now, surgery_handoff);
            p.spawn = self.now;
            p.exam_followthrough = false;
            p.exam_returning = false;
            p.referral_returning = false;
            p.return_queue_due = None;
            self.place(p, true, false);
            self.emit(
                "change",
                Some(self.patients.len() - 1),
                if surgery_handoff {
                    "上班手术交接 · 继续术中流程".into()
                } else {
                    "上班留观交接 · 继续复评".into()
                },
            );
        }
        if self.pressure_shift() {
            for _ in self.occupied_critical_slots()..2 { self.critical_arrival(); }
        }
        // Reserve one existing opening slot for a campaign's scripted case.
        if self.mode == "campaign" {
            let opener = all_cases().iter().position(|case| {
                case["department"] == self.department
                    && case["campaignOpeningLevel"].as_i64() == Some(i64::from(self.level))
            });
            if let Some(index) = opener {
                self.spawn(index);
            }
        }
        for _ in self.patients.len()..count {
            self.arrival();
        }
        self.schedule_arrival();
    }

    fn rescuing(&self) -> bool {
        self.patients
            .iter()
            .any(|p| p.status == "active" && p.critical && !p.stabilized && p.surgery_until == 0)
    }

    pub(super) fn register_exam_followthrough(&mut self) {
        if self.phase != "game" || self.now < self.end {
            return;
        }
        let mut count = 0;
        for p in &mut self.patients {
            if !p.exam_followthrough && p.awaits_followthrough() {
                p.exam_followthrough = true;
                count += 1;
            }
        }
        if count > 0 {
            self.exam_overtime = true;
            if self.next_arrival >= self.end {
                self.next_arrival = 0;
            }
            self.notify(format!(
                "延时接诊：等待 {count} 位患者完成检查、转介或留观处置，不再接收新患者"
            ));
        }
    }

    // 两种加班各自独立结算：
    // - 检查延时结束不中断仍在进行的抢救；
    // - 抢救达到 60 分钟上限或无可操作患者时照常结算，但不踢走仍在续诊的检查患者。
    pub(crate) fn finish_empty_overtime(&mut self) {
        if self.phase != "game" {
            return;
        }
        // Reconcile in-flight work before deciding the last visit has ended.
        self.register_exam_followthrough();
        if self.exam_overtime {
            self.assign_waiting();
            if !self.patients.iter().any(|p| {
                p.exam_followthrough
                    && matches!(p.status.as_str(), "examining" | "referring" | "waiting" | "active")
            }) {
                self.exam_overtime = false;
            }
        }
        if self.overtime {
            self.assign_waiting();
            let capped = self.now >= self.end + 60;
            // An occupied operating room is still unfinished care; a temporarily
            // unavailable patient is not a reason to settle the operation early.
            let no_operable = !self.patients.iter().any(|p| p.status == "active" || p.surgery_until > 0);
            if capped || no_operable {
                if capped
                    && !self.overtime_settled
                    && self
                        .patients
                        .iter()
                        .any(|p| p.status == "active" && p.critical && !p.stabilized)
                {
                    self.stats.unstable_prognosis += 1;
                    self.refresh_rating();
                }
                self.overtime = false;
                self.overtime_settled = true;
                if self.exam_overtime {
                    self.notify("抢救加班已结算，继续等待返诊患者完成接诊".into());
                }
            }
        }
        if self.now >= self.end && !self.overtime && !self.exam_overtime {
            self.finish(false);
        }
    }

    pub(crate) fn finish(&mut self, early: bool) {
        if self.phase != "game" {
            return;
        }
        for p in &mut self.patients {
            p.prepare_service_handoff(self.now, !early && p.can_carry());
        }
        self.doctor.settle_diagnosis(&mut self.coins, self.now, !early);
        self.early = early;
        self.phase = "handoff".into();
        self.refresh_score();
        if !early {
            if self.mode == "endless" {
                self.endless_best = self.endless_best.max(self.level);
            } else if (1..=8).contains(&self.level) {
                let best = &mut self.progress[(self.level - 1) as usize];
                *best = (*best).max(self.stars);
                self.unlocked = self.unlocked.max((self.level + 1).min(8));
                self.record_naiwa_completion(self.level);
            }
        }
    }
}


#[cfg(test)]
mod tests;

#[cfg(test)]
mod deadline_tests;

#[cfg(test)]
mod independent_merge_review;

#[cfg(test)]
mod patient_transition_tests;
