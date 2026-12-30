//! Bed ownership, fallback rules, candidate queue and same-boundary assignment.
//! Clinical services signal a completed return; this module owns placement and
//! the bed / queued-return notices. Time and clinical progression remain outside.
use super::*;

impl Game {
    pub(super) fn place(&mut self, mut p: Patient, ward: bool, fallback: bool) {
        p.slot = self.free_slot(ward, fallback).unwrap_or_default();
        let waiting = p.slot.is_empty();
        p.status = if waiting { "waiting" } else { "active" }.into();
        let chief = p.data()["chiefComplaint"]
            .as_str()
            .unwrap_or("")
            .trim()
            .trim_matches(&['「', '」'][..]);
        let preview: String = if chief.chars().count() > 20 {
            format!("{}…", chief.chars().take(20).collect::<String>())
        } else if !chief.is_empty() {
            chief.to_owned()
        } else {
            "待接诊".into()
        };
        let is_followup = p.name.contains("（复诊）");
        let text = format!(
            "{}{}{}",
            preview,
            if p.variant > 0 { "（变体）" } else { "" },
            if waiting { "（候诊）" } else { "" }
        );
        let case_idx = p.case;
        self.patients.push(p);
        let idx = self.patients.len() - 1;
        if !is_followup {
            self.recent_cases.retain(|&c| c != case_idx);
            self.recent_cases.push(case_idx);
            if self.recent_cases.len() > 28 {
                let drop = self.recent_cases.len() - 28;
                self.recent_cases.drain(0..drop);
            }
        }
        self.emit(
            if is_followup { "followup" } else { "admit" },
            Some(idx),
            text,
        );
    }

    pub(crate) fn outpatient_capacity(&self) -> i32 {
        match (self.department.as_str(), self.night()) {
            ("psychiatry", false) => 9,
            ("psychiatry", true) => 4,
            (_, false) => 6,
            (_, true) => 2,
        }
    }

    fn free_slot_of_type_except(&self, ward: bool, leaving: Option<usize>) -> Option<String> {
        let (kind, n) = if ward { ("wd", 6) } else { ("op", self.outpatient_capacity()) };
        (1..=n).map(|i| format!("{kind}-{i:02}")).find(|key| {
            !self.patients.iter().enumerate().any(|(i,p)| Some(i) != leaving && p.status == "active" && p.slot == *key)
        })
    }

    fn free_slot_except(&self, prefer_ward: bool, fallback: bool, leaving: Option<usize>) -> Option<String> {
        self.free_slot_of_type_except(prefer_ward, leaving).or_else(|| {
            let may_switch = if prefer_ward { fallback } else { self.department != "psychiatry" };
            if may_switch { self.free_slot_of_type_except(!prefer_ward, leaving) } else { None }
        })
    }

    pub(crate) fn free_slot(&self, prefer_ward: bool, fallback: bool) -> Option<String> {
        self.free_slot_except(prefer_ward, fallback, None)
    }

    // An occupied bed may be released after the rescue cap only to admit a
    // currently blocked, eligible return. Both checks use the actual placement rules.
    pub(crate) fn unblocks_followthrough(&self, i: usize) -> bool {
        let slot = self.patients[i].slot.as_str();
        self.patients.iter().any(|p|
            p.status == "waiting" && p.exam_followthrough && p.is_returning()
            && self.available_waiting_slot(p).is_none()
            && self.waiting_slot_except(p, Some(i)).as_deref() == Some(slot))
    }

    fn available_waiting_slot(&self, p: &Patient) -> Option<String> {
        self.waiting_slot_except(p, None)
    }

    fn waiting_slot_except(&self, p: &Patient, leaving: Option<usize>) -> Option<String> {
        if self.exam_overtime && !p.exam_followthrough { return None; }
        if p.surgery_until > 0 || p.carried { return self.free_slot_of_type_except(true, leaving); }
        if p.referral_returning { return self.free_slot_of_type_except(p.exam_from_ward, leaving); }
        let classic_night = self.department != "psychiatry" && self.night();
        let ward = if p.exam_returning {
            p.exam_from_ward
        } else {
            self.department != "psychiatry" && (self.night() || p.critical || p.needs_admission)
        };
        self.free_slot_except(ward, classic_night, leaving)
    }

    // The queue claims a newly freed bed, returns first, before the action charges any time.
    pub(crate) fn assign_available_waiters(&mut self) -> bool {
        if self.phase == "game" && self.patients.iter().any(|p| {
            p.status == "waiting" && self.available_waiting_slot(p).is_some()
        }) {
            self.assign_waiting();
            true
        } else {
            false
        }
    }

    pub(crate) fn assign_waiting(&mut self) {
        // Returning from an off-bed service continues the original visit.
        let mut queue: Vec<_> = self
            .patients
            .iter()
            .enumerate()
            .filter(|(_, p)| p.status == "waiting")
            .map(|(i, p)| (!p.is_returning(), p.return_queue_due.unwrap_or(p.spawn), i))
            .collect();
        queue.sort_unstable();
        for (_, _, i) in queue {
            if let Some(slot) = self.available_waiting_slot(&self.patients[i]) {
                let p = &mut self.patients[i];
                p.slot = slot;
                p.status = "active".into();
                let done = std::mem::take(&mut p.exam_batch_done);
                let prefix = if done.is_empty() {
                    String::new()
                } else {
                    format!("检查结果已回报：{}，", done.join("、"))
                };
                let notice = if p.referral_returning {
                    Some(("referral", "转介结果已回，已返回续诊".into()))
                } else if p.exam_returning {
                    // The report may already have been published while the bed was full.
                    // Assignment, not another report, is the new event.
                    Some(("lab", format!("{prefix}已返回续诊")))
                } else {
                    Some(("admit", "已入格".into()))
                };
                p.exam_returning = false;
                p.referral_returning = false;
                p.return_queue_due = None;
                if let Some((kind, event)) = notice {
                    self.emit(kind, Some(i), event);
                }
            }
        }
    }

    pub(super) fn assign_boundary_waiters(&mut self, returning: &[usize]) {
        self.assign_available_waiters();
        for &i in returning {
            if self.patients[i].status != "waiting" { continue; }
            if self.patients[i].referral_returning {
                self.emit("referral", Some(i), "转介结果已回，等候空位续诊".into());
            } else if self.patients[i].exam_returning {
                let done = std::mem::take(&mut self.patients[i].exam_batch_done);
                let msg = if done.is_empty() {
                    "检查已全部完成，等候空位续诊".into()
                } else {
                    format!("检查结果已回报：{}，等候空位续诊", done.join("、"))
                };
                self.emit("lab", Some(i), msg);
            }
        }
    }

    // The random chance to leave is per action. Waiting minutes are tracked
    // on the clinical timeline so a mid-action bed transfer does not backdate care.
    pub(super) fn settle_waiting_departures(&mut self) {
        for i in 0..self.patients.len() {
            let p = &mut self.patients[i];
            if p.status == "waiting"
                && p.wait > 30
                && !p.is_returning()
                && !p.critical
                && p.severity < 3
                && rand::thread_rng().gen_bool(0.18)
            {
                p.status = "left".into();
                p.pending_exams.clear();
                self.stats.left += 1;
                self.emit("change", Some(i), "候诊超时离院".into());
            }
        }
        self.assign_waiting();
    }

}
