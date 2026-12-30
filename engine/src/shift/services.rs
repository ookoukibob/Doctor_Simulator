//! Pending off-bed / ward / surgery service queries and handoff clock conversion.
//! Pure enumeration preserves per-patient insertion order; the timeline alone
//! decides event precedence and consumes services at the actual clock boundary.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ServiceKind {
    Exams,
    Referral,
    WardPlan,
    SurgeryReady,
    Surgery,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PendingService {
    pub(super) kind: ServiceKind,
    pub(super) patient: usize,
    pub(super) due_at: i32,
}

impl Patient {
    /// Return the scheduled events due by the requested boundary, in the
    /// original insertion order. Exam batches are distinct by due time; a
    /// preparing operation publishes preparation, not completion, until begun.
    pub(super) fn pending_services_until(&self, i: usize, end: i32) -> Vec<PendingService> {
        let mut services = Vec::new();
        let mut push = |kind, due_at| services.push(PendingService { kind, patient: i, due_at });
        let exam_times: std::collections::BTreeSet<_> = self.pending_exams.iter()
            .map(|exam| exam.due_at).filter(|&at| at <= end).collect();
        for due_at in exam_times {
            push(ServiceKind::Exams, due_at);
        }
        if let Some(pending) = self.pending_referral.as_ref().filter(|r| r.due_at <= end) {
            push(ServiceKind::Referral, pending.due_at);
        }
        if self.ward_plan_due_at > 0 && self.ward_plan_due_at <= end {
            push(ServiceKind::WardPlan, self.ward_plan_due_at);
        }
        if self.surgery_preparing && self.surgery_prep_until > 0 && self.surgery_prep_until <= end {
            push(ServiceKind::SurgeryReady, self.surgery_prep_until);
        } else if !self.surgery_preparing && self.surgery_until > 0 && self.surgery_until <= end {
            push(ServiceKind::Surgery, self.surgery_until);
        }
        services
    }

    /// Outstanding work's final deadlines, not the next event collection.
    /// In particular, surgery's *end* bounds a possible smart wait even while
    /// its earlier preparation event is actionable. Overdue exam/referral
    /// orders remain outstanding even if their stored deadline is nonpositive.
    fn service_deadlines(&self) -> impl Iterator<Item = i32> + '_ {
        self.pending_exams.iter().map(|e| e.due_at)
            .chain(self.pending_referral.iter().map(|r| r.due_at))
            .chain((self.ward_plan_due_at > 0).then_some(self.ward_plan_due_at))
            .chain((self.surgery_until > 0).then_some(self.surgery_until))
    }

    fn service_horizon(&self) -> Option<i32> {
        self.service_deadlines().filter(|&due| due > 0).max()
    }

    fn has_pending_service(&self) -> bool {
        self.service_deadlines().next().is_some()
    }

    /// Store eligible service deadlines once, as durations from this handoff.
    /// Ineligible/early charts retain the original historical status but cancel
    /// their exam work; the existing unresolved operation duration is retained.
    pub(super) fn prepare_service_handoff(&mut self, now: i32, carry: bool) {
        if carry {
            for order in &mut self.pending_exams {
                order.due_at = (order.due_at - now).max(0);
            }
            if self.ward_plan_due_at > 0 {
                self.ward_plan_due_at = (self.ward_plan_due_at - now).max(1);
            }
            if self.surgery_preparing {
                self.surgery_prep_until = (self.surgery_prep_until - now).max(0);
            }
        } else {
            self.pending_exams.clear();
        }
        if self.surgery_until > 0 {
            self.surgery_until = (self.surgery_until - now).max(1);
        }
    }

    /// Rebase carried durations onto the new shift's clock exactly once.
    pub(super) fn resume_service_handoff(&mut self, now: i32, surgery_handoff: bool) {
        if surgery_handoff {
            self.surgery_until = now.saturating_add(self.surgery_until);
            if self.surgery_preparing {
                self.surgery_prep_until = now.saturating_add(self.surgery_prep_until);
            }
        }
        for order in &mut self.pending_exams {
            order.due_at = now.saturating_add(order.due_at);
        }
        if self.ward_plan_due_at > 0 {
            self.ward_plan_due_at = now.saturating_add(self.ward_plan_due_at);
        }
    }
}

impl Game {
    /// A finite upper bound on an event-driven wait. Patient deterioration or
    /// the next service boundary can interrupt this wait earlier. This is not
    /// a prediction of the next dynamic clinical event.
    pub(crate) fn standby_horizon(&self) -> Result<i32, String> {
        if self.overtime {
            return Ok(self.end.saturating_add(60));
        }
        if !self.exam_overtime {
            return Ok(self.end);
        }
        let mut horizon = self.now;
        for p in &self.patients {
            if let Some(due) = p.service_horizon() {
                horizon = horizon.max(due);
            }
            if p.critical && !p.stabilized && p.countdown > 0
                && matches!(p.status.as_str(), "active" | "waiting" | "examining" | "referring")
            {
                horizon = horizon.max(self.now.saturating_add(p.countdown));
            }
        }
        if horizon == self.now && !self.patients.iter().any(Patient::has_pending_service) {
            return Err("暂无可等待的事件，请先处理当前患者或腾出床位".into());
        }
        Ok(horizon)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enumeration_retains_batch_dedup_and_insertion_order_while_horizon_tracks_operation_end() {
        let mut p = Patient {
            pending_exams: vec![
                PendingExam {id:"tsh".into(), due_at:490},
                PendingExam {id:"cbc".into(), due_at:470},
                PendingExam {id:"glu".into(), due_at:490}
            ],
            pending_referral: Some(PendingReferral {id:"fixture".into(),due_at:485}),
            ward_plan_due_at:485,surgery_preparing:true,surgery_prep_until:480,surgery_until:510,
            ..Patient::default()
        };
        let expected = |kind,due_at| PendingService {kind,patient:7,due_at};
        let services = p.pending_services_until(7,490);
        assert_eq!(services,vec![
            expected(ServiceKind::Exams,470),expected(ServiceKind::Exams,490),
            expected(ServiceKind::Referral,485),expected(ServiceKind::WardPlan,485),
            expected(ServiceKind::SurgeryReady,480)
        ]);
        assert_eq!(p.service_horizon(),Some(510));
        p.surgery_preparing=false;
        assert_eq!(p.pending_services_until(7,490).len(),4);
        assert_eq!(p.pending_services_until(7,510).last(),Some(&expected(ServiceKind::Surgery,510)));
    }

    #[test]
    fn overdue_service_is_pending_even_if_it_does_not_extend_wait() {
        let mut g=Game {phase:"game".into(),now:1020,end:1020,exam_overtime:true,..Game::default()};
        assert!(g.standby_horizon().is_err());
        let p=Patient {pending_referral:Some(PendingReferral {id:"fixture".into(),due_at:0}),..Patient::default()};
        g.patients.push(p);
        assert_eq!(g.standby_horizon().unwrap(),1020);
        g.overtime=true;
        assert_eq!(g.standby_horizon().unwrap(),1080);
    }

    #[test]
    fn handoff_conversion_preserves_the_existing_relative_deadline_contract() {
        let mut p=Patient {
            pending_exams:vec![PendingExam {id:"tsh".into(),due_at:1020},PendingExam {id:"cbc".into(),due_at:1030}],
            ward_plan_due_at:1040,surgery_preparing:true,surgery_prep_until:1020,surgery_until:1060,
            ..Patient::default()
        };
        let mut early=p.clone();
        early.prepare_service_handoff(1020,false);
        assert!(early.pending_exams.is_empty());
        assert_eq!((early.ward_plan_due_at,early.surgery_prep_until,early.surgery_until),(1040,1020,40));
        p.prepare_service_handoff(1020,true);
        assert_eq!(p.pending_exams.iter().map(|e|e.due_at).collect::<Vec<_>>(),vec![0,10]);
        assert_eq!((p.ward_plan_due_at,p.surgery_prep_until,p.surgery_until),(20,0,40));
        p.resume_service_handoff(480,true);
        assert_eq!(p.pending_exams.iter().map(|e|e.due_at).collect::<Vec<_>>(),vec![480,490]);
        assert_eq!((p.ward_plan_due_at,p.surgery_prep_until,p.surgery_until),(500,480,520));
    }
}
