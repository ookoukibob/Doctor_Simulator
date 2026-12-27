//! Patient lifecycle transitions. The timeline owns when each event occurs;
//! this module owns terminal patient state, death ledgers, opening fresh
//! critical windows and per-minute clinical progression (not the game clock).
use super::*;

// Computed once per advance; inspect the template only when a critical period starts.
pub(crate) struct CriticalWindows {
    base: i32,
    reviewed_joint: i32,
}
impl CriticalWindows {
    pub(crate) fn for_case(&self, case: &V) -> i32 {
        if self.reviewed_joint > self.base
            && regimens::requires_review(case)
            && !case["wardPlan"].is_object()
            && !ids(case, "correctDeviceIds").is_empty()
            && regimens::has_medication_route(case)
        {
            self.reviewed_joint
        } else {
            self.base
        }
    }
}

impl Game {
    pub(crate) fn critical_windows(&self) -> CriticalWindows {
        let base = match self.difficulty.as_str() {
            "easy" => 90,
            "hard" => 55,
            "hell" => 40,
            _ => 70,
        };
        // Settlement is immediate on the second order. Cover the prerequisites and
        // the longer first order, plus five actual minutes rather than a scaled action.
        let reviewed_joint = self.minutes(5)
            + self.minutes(10)
            + self.minutes(5)
            + self.minutes(5).max(self.minutes(10))
            + 5;
        CriticalWindows {
            base,
            reviewed_joint,
        }
    }

    /// Record one live-to-dead transition. Callers have already determined that
    /// the critical clock expired. Keep notification order, simultaneous-event
    /// scheduling, failure thresholds, refresh, and bed assignment with the
    /// current-clock and elapsed-minute coordinators.
    pub(super) fn record_patient_death(&mut self, i: usize) -> bool {
        let p = &mut self.patients[i];
        if !matches!(p.status.as_str(), "active" | "waiting" | "examining" | "referring") {
            return false;
        }
        p.status = "deceased".into();
        p.countdown = 0;
        p.clear_pending_after_death();
        self.stats.deaths += 1;
        if self.mode == "endless" {
            self.endless_deaths += 1;
        }
        true
    }
}

impl Patient {
    /// Open a genuinely new critical episode only. Do not call for an already
    /// running period, restored carry, or a new service in the same episode.
    /// Clinical context (severity, stability, deterioration and provenance)
    /// remains the caller's responsibility.
    pub(crate) fn begin_critical_episode(&mut self, countdown: i32) {
        self.critical = true;
        self.countdown = countdown;
        self.critical_rescue_extension_used = false;
        self.critical_rescue_extension_minutes = 0;
    }

    pub(super) fn cancel_surgery(&mut self) {
        self.surgery_until = 0;
        self.surgery_prep_until = 0;
        self.surgery_preparing = false;
        self.surgery_id.clear();
    }

    fn clear_pending_after_death(&mut self) {
        self.slot.clear();
        self.pending_exams.clear();
        self.pending_referral = None;
        self.referral_returning = false;
        self.exam_returning = false;
        self.return_queue_due = None;
        self.exam_followthrough = false;
        self.exam_batch_done.clear();
        self.ward_plan_due_at = 0;
        self.ward_plan_orders.clear();
        self.cancel_surgery();
    }

}

impl Patient {
    pub(super) fn progress_minute(
        &mut self,
        rate: f64,
        windows: &CriticalWindows,
        allow_critical: bool,
        messages: &mut Vec<String>,
    ) -> bool {
        let was_unwell = self.critical || self.unstable;
        let was_counting = self.critical && !self.stabilized;
        let c = self.data();
        if allow_critical
            && !self.critical
            && c["canBecomeCritical"] == true
            && !self.stabilized
            && !self.prevented
        {
            let penalty = if self.outcome == "worsened" { 1.6 } else { 1. };
            self.progression -= rate
                * penalty
                * if self.correct == Some(false) {
                    1.25
                } else {
                    1.
                };
            if self.progression <= 0. {
                self.severity = 5;
                self.complexity = (self.complexity - 12).clamp(-100, -91);
                self.face = "F6".into();
                self.begin_critical_episode(windows.for_case(c));
                messages.push("已转为危重，需立即处理".to_owned());
            }
        }
        if was_unwell && !self.ward_plan_complete() {
            self.deterioration -= rate;
            if self.deterioration <= 0. {
                // Preserve easy's legacy grace period, without applying the higher
                // difficulty rates twice (the minute is already scaled above).
                self.deterioration = if self.critical { 35. } else { 50. } / rate.min(1.);
                if self.severity < 5 {
                    self.severity += 1;
                    self.complexity = (self.complexity
                        + c["deteriorationStep"].as_i64().unwrap_or(-12) as i32)
                        .max(-100);
                    for i in [1, 0] {
                        if c["complexityProgression"][i]
                            .as_i64()
                            .is_some_and(|t| self.complexity as i64 <= t)
                        {
                            if let Some(face) = c["faceProgression"][i + 1].as_str() {
                                self.face = face.into();
                            }
                            break;
                        }
                    }
                    messages.push("病情加重".to_owned());
                }
            }
        }
        was_counting && self.tick_countdown(messages)
    }

    // Return the deadline event; the game owns the actual terminal transition,
    // so countdown and current-clock expiry cannot write two death ledgers.
    pub(super) fn tick_countdown(&mut self, messages: &mut Vec<String>) -> bool {
        let old = self.countdown;
        self.countdown = self.countdown.saturating_sub(1).max(0);
        if self.countdown <= 0 {
            messages.push("不幸去世".to_owned());
            true
        } else {
            if old > 20 && self.countdown <= 20 {
                messages.push(format!("危重 · 剩余约 {} 分钟", self.countdown));
            }
            false
        }
    }
}
