//! Read-only clinical and workflow eligibility. A visible option is not
//! necessarily executable: the action entry separately checks the current
//! patient's service/phase, and clinical handlers still own corrective effects.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RequirementCode {
    Diagnosis,
    CorrectDiagnosis,
    InformantInterview,
    InitialTreatmentStability,
    Admission,
    InitialMonitoring,
    ReassessmentExam,
    WardRenalReport,
    WardAbgReport,
    WardOtherReport,
}

impl RequirementCode {
    fn code(self) -> &'static str {
        match self {
            Self::Diagnosis => "diagnosis_required",
            Self::CorrectDiagnosis => "correct_diagnosis_required",
            Self::InformantInterview => "informant_interview_required",
            Self::InitialTreatmentStability => "initial_treatment_stability_required",
            Self::Admission => "admission_required",
            Self::InitialMonitoring => "initial_monitoring_required",
            Self::ReassessmentExam => "reassessment_exam_required",
            Self::WardRenalReport => "ward_renal_report_required",
            Self::WardAbgReport => "ward_abg_report_required",
            Self::WardOtherReport => "ward_other_report_required",
        }
    }
}

/// The predicate that creates a requirement supplies both its stable code and
/// its existing display label. Labels are deliberately not parsed as codes:
/// a reassessment's examination prompt may be authored by an individual case.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Requirement {
    code: RequirementCode,
    label: &'static str,
}
impl Requirement {
    fn new(code: RequirementCode, label: &'static str) -> Self {
        Self { code, label }
    }
}

pub(crate) fn missing_labels(requirements: &[Requirement]) -> Vec<&'static str> {
    requirements.iter().map(|r| r.label).collect()
}
pub(crate) fn missing_codes(requirements: &[Requirement]) -> Vec<&'static str> {
    requirements.iter().map(|r| r.code.code()).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DrugBlockReason {
    Inactive,
    Surgery,
    WardInProgress,
    WardPlan,
    Completed,
    NoRoute,
    Prerequisites,
    NoOptions,
}
impl DrugBlockReason {
    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::Inactive => "inactive",
            Self::Surgery => "surgery",
            Self::WardInProgress => "ward_in_progress",
            Self::WardPlan => "ward_plan",
            Self::Completed => "completed",
            Self::NoRoute => "no_route",
            Self::Prerequisites => "prerequisites",
            Self::NoOptions => "no_options",
        }
    }

    pub(crate) fn order_error(self, p: &Patient) -> String {
        match self {
            Self::WardPlan => WARD_DRUG_REDIRECT.into(),
            Self::NoRoute => "本病例没有普通用药治疗路线".into(),
            Self::Completed => "患者已完成有效治疗".into(),
            Self::Prerequisites => format!("用药前请完成：{}", p.medication_missing().join("、")),
            _ => "当前没有可开立的普通用药".into(),
        }
    }
}

/// These blockers describe command-time state, not the existence of a
/// historical option in the read-only patient projection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PatientActionBlock {
    Referring,
    Examining,
    AwayOrSurgery,
    WardInProgress,
    RescueWindowClosed,
    NewServiceRestricted,
}
impl PatientActionBlock {
    pub(crate) fn message(self) -> &'static str {
        match self {
            Self::Referring => "患者正在转介，回来后才能继续接诊",
            Self::Examining => "患者正在检查，回来后才能继续接诊",
            Self::AwayOrSurgery => "患者不在床位或正在手术",
            Self::WardInProgress => "留观处置正在执行，床位保留；完成后可继续接诊",
            Self::RescueWindowClosed => "抢救加班已结束，仅可处理续诊患者",
            Self::NewServiceRestricted => "延时接诊期间仅处理续诊患者的新增检查或转介",
        }
    }
}

impl Game {
    pub(crate) fn patient_action_block(
        &self,
        i: usize,
        p: &Patient,
        kind: &str,
    ) -> Option<PatientActionBlock> {
        use PatientActionBlock::*;
        if p.status == "referring" {
            Some(Referring)
        } else if p.status == "examining" {
            Some(Examining)
        } else if p.status != "active" || p.surgery_until > 0 {
            Some(AwayOrSurgery)
        } else if p.ward_plan_due_at > 0 {
            Some(WardInProgress)
        } else if self.exam_overtime
            && self.now >= self.end.saturating_add(60)
            && !p.exam_followthrough
            && !(kind == "discharge" && self.unblocks_followthrough(i))
        {
            Some(RescueWindowClosed)
        } else {
            let off_bed_order = kind == "exam"
                || kind == "care"
                    && p.data()["carePlan"]
                        .as_array()
                        .is_some_and(|rows| !rows.is_empty());
            (off_bed_order && self.exam_overtime && !p.exam_followthrough)
                .then_some(NewServiceRestricted)
        }
    }
}

impl Patient {
    // Review requirements are computed from the current chart, not persisted
    // as separate flags or inferred from whether the interface shows a button.
    pub(crate) fn medication_ready(&self) -> bool {
        self.medication_requirements().is_empty()
    }

    pub(crate) fn medication_requirements(&self) -> Vec<Requirement> {
        use RequirementCode::*;
        let review = regimens::requires_review(self.data());
        let mut missing = Vec::new();
        if self.diagnosis.is_empty() || review && self.correct != Some(true) {
            missing.push(if review {
                Requirement::new(CorrectDiagnosis, "确认正确诊断")
            } else {
                Requirement::new(Diagnosis, "开具诊断")
            });
        }
        if review && !self.interviewed {
            missing.push(Requirement::new(InformantInterview, "知情人访谈"));
        }
        missing
    }

    pub(crate) fn medication_missing(&self) -> Vec<&'static str> {
        missing_labels(&self.medication_requirements())
    }

    /// Why ordinary prescribing is unavailable. Ward medication has its own pathway.
    pub(crate) fn drug_block_reason(&self) -> Option<DrugBlockReason> {
        use DrugBlockReason::*;
        if self.status != "active" {
            Some(Inactive)
        } else if self.surgery_until > 0 {
            Some(Surgery)
        } else if self.ward_plan_due_at > 0 {
            Some(WardInProgress)
        } else if self.data()["wardPlan"].is_object() {
            Some(if self.ward_plan_complete() {
                Completed
            } else {
                WardPlan
            })
        } else if self.outcome == "improved" {
            Some(Completed)
        } else if !regimens::has_medication_route(self.data()) {
            Some(NoRoute)
        } else if !self.medication_ready() {
            Some(Prerequisites)
        } else {
            None
        }
    }

    /// Prerequisites for an authored referral, in the original rejection
    /// order. A fallback referral is handled separately by open_referral.
    pub(crate) fn referral_missing_requirements(&self) -> Vec<Requirement> {
        use RequirementCode::*;
        let c = self.data();
        let mut missing = Vec::new();
        if has_specialty(c) {
            if self.correct != Some(true) {
                missing.push(Requirement::new(CorrectDiagnosis, "请先确认首诊诊断"));
            }
            if !ids(c, "correctDeviceIds").is_empty()
                && (self.treatment_tier != "monitoring" || !self.ward_monitor_ready())
            {
                missing.push(Requirement::new(InitialMonitoring, "请先落实当前病例的床旁监护与支持"));
            }
        }
        missing
    }

    pub(crate) fn reassessment_missing_requirements(&self) -> Vec<Requirement> {
        use RequirementCode::*;
        let mut missing = Vec::new();
        if self.correct != Some(true) {
            missing.push(Requirement::new(CorrectDiagnosis, "确认首诊诊断"));
        }
        if self.outcome != "improved" || !self.stabilized || self.unstable {
            missing.push(Requirement::new(
                InitialTreatmentStability,
                "完成首诊治疗并稳定病情",
            ));
        }
        if !self.slot.starts_with("wd-") {
            missing.push(Requirement::new(Admission, "收治入院"));
        }
        if !self.interviewed {
            missing.push(Requirement::new(InformantInterview, "完成知情人访谈"));
        }
        let review = &self.data()["reassessment"];
        if ids(review, "requiredExamIds")
            .iter()
            .any(|id| !self.exams.iter().any(|e| e["id"] == *id))
        {
            let prompt = review["examPrompt"].as_str().unwrap_or("等待复评检查回报");
            missing.push(Requirement::new(ReassessmentExam, prompt));
        }
        missing
    }

    pub(crate) fn reassessment_requirements(&self) -> Vec<&'static str> {
        missing_labels(&self.reassessment_missing_requirements())
    }

    pub(crate) fn ward_plan_missing_requirements(&self) -> Vec<Requirement> {
        use RequirementCode::*;
        let mut missing = Vec::new();
        if self.correct != Some(true) {
            missing.push(Requirement::new(CorrectDiagnosis, "确认首诊诊断"));
        }
        if !self.ward_monitor_ready() {
            missing.push(Requirement::new(InitialMonitoring, "完成首诊监护"));
        }
        if !self.slot.starts_with("wd-") {
            missing.push(Requirement::new(Admission, "收治入院"));
        }
        let required = ids(&self.data()["wardPlan"], "requiredExamIds");
        for (id, code, label) in [
            ("renal", WardRenalReport, "等待肾功能回报"),
            ("abg", WardAbgReport, "等待血气分析回报"),
        ] {
            if required.iter().any(|r| r == id) && !self.exams.iter().any(|exam| exam["id"] == id) {
                missing.push(Requirement::new(code, label));
            }
        }
        if required.iter().any(|id| {
            !matches!(id.as_str(), "renal" | "abg")
                && !self.exams.iter().any(|exam| exam["id"] == *id)
        }) {
            missing.push(Requirement::new(WardOtherReport, "等待其他留观检查回报"));
        }
        missing
    }

    pub(crate) fn ward_plan_requirements(&self) -> Vec<&'static str> {
        missing_labels(&self.ward_plan_missing_requirements())
    }
    pub(crate) fn is_returning(&self) -> bool {
        self.exam_returning || self.referral_returning
    }

    pub(crate) fn awaits_followthrough(&self) -> bool {
        (self.status == "examining" && !self.pending_exams.is_empty())
            || (self.status == "referring" && self.pending_referral.is_some())
            || (self.status == "waiting" && self.is_returning())
            || (self.status == "active" && self.ward_plan_due_at > 0)
    }

    pub(crate) fn can_carry(&self) -> bool {
        let surgery_in_progress = matches!(self.status.as_str(), "active" | "waiting")
            && self.surgery_until > 0
            && !self.surgery_id.is_empty();
        let reassessment_pending = self.data()["reassessment"].is_object()
            && self.reassessment_result.is_null()
            && !self.carried
            && self.status == "active"
            && self.slot.starts_with("wd-")
            && self.outcome == "improved"
            && self.stabilized
            && !self.unstable
            && self.correct == Some(true)
            && !self.treated_wrong_dx
            && self.report.is_null();
        surgery_in_progress || reassessment_pending
    }

    pub(crate) fn ward_monitor_ready(&self) -> bool {
        self.stabilized
            && !self.unstable
            && match_devices(self.data(), &ids(self.data(), "correctDeviceIds"), &self.settled_devices)
                .missing.is_empty()
    }

    pub(crate) fn ward_plan_complete(&self) -> bool {
        // A settled result belongs to this episode. Editing the diagnosis
        // changes diagnosis scoring, but only a real relapse clears the result.
        self.data()["wardPlan"].is_object()
            && self.outcome == "improved"
            && self.stabilized
            && !self.unstable
            && !self.treated_wrong_dx
            && number(&self.ward_plan_result["medication"]) > 0
            && number(&self.ward_plan_result["care"]) == 10
    }
}
