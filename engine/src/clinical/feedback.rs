//! Clinical feedback projection: preserve the pending correction and its
//! hint-safe rendering. Clinical decision, treatment score and coin settlement
//! remain the respective assessment, order and reward responsibilities.
use super::*;

impl Patient {
    // One latest corrective message per visit, but a successful unrelated action
    // is not evidence that the outstanding correction was resolved.
    pub(super) fn clear_feedback(&mut self, kind: ClinicalFeedbackKind) {
        if self.clinical_feedback.as_ref().is_some_and(|feedback| feedback.kind == kind) {
            self.clinical_feedback = None;
        }
    }

    // A successful rescue resolves the current deterioration, not the original
    // operation, its score, an unrelated warning, or a redundant-operation warning.
    pub(super) fn resolve_postoperative_instability(&mut self) {
        if self.surgery_history.last().is_some_and(|entry|
            matches!(entry["kind"].as_str(), Some("wrong" | "unindicated"))
        ) {
            self.clear_feedback(ClinicalFeedbackKind::Surgery);
        }
    }

}

impl Game {
    pub(super) fn emit_clinical_feedback(
        &mut self,
        i: usize,
        kind: ClinicalFeedbackKind,
        text: String,
        hint_text: Option<String>,
        notice_kind: &str,
    ) {
        let notice = if self.settings["hintsEnabled"] == true {
            hint_text.as_ref().unwrap_or(&text)
        } else {
            &text
        }.clone();
        self.patients[i].clinical_feedback = Some(ClinicalFeedback { kind, text, hint_text });
        self.emit(notice_kind, Some(i), notice);
    }

    pub(super) fn corrective(&mut self, i: usize, kind: ClinicalFeedbackKind, text: String) {
        self.emit_clinical_feedback(i, kind, text, None, "change");
    }

}

// Warnings describe submitted unnecessary/risky choices without naming an
// answer or treating all extra instruments as contraindicated.
pub(super) fn order_warnings(risky: i32, extra_drugs: i32, extra_devices: i32) -> String {
    let mut warnings = Vec::new();
    if risky > 0 {
        warnings.push(format!("处方包含不适用或存在风险的药物/仪器 {risky} 项，请核对禁忌与适应症"));
    }
    if extra_drugs > 0 {
        warnings.push(format!("额外药物 {extra_drugs} 项"));
    }
    if extra_devices > 0 {
        warnings.push(format!("额外仪器 {extra_devices} 项"));
    }
    if warnings.is_empty() { String::new() } else { format!("{}。", warnings.join("；")) }
}

// Describe each incomplete side independently, without changing which combinations
// qualify as effective or which incomplete submissions incur a penalty.
pub(super) fn incomplete_order_clue(
    p: &Patient,
    plans: &[regimens::ScoredPlan],
    drugs_covered: bool,
    required_devices: &[String],
    show_hint: bool,
) -> String {
    let mut issues = Vec::new();
    if !drugs_covered && regimens::has_medication_route(p.data()) {
        // Only a regimen containing every selected drug can be safely described as
        // needing additions. Never union alternative plans or imply a mixed plan is valid.
        let compatible = plans
            .iter()
            .filter(|plan| p.drugs.iter().all(|id| plan.drugs.contains(id)))
            .min_by_key(|plan| (plan.penalty, plan.drugs.len()));
        let mut issue = if compatible.is_some() {
            "药物方案不完整（核心对因药物或配套用药仍有缺项）".to_owned()
        } else {
            "药物方案与有效组合不符（核心对因药物或配套用药），请结合诊断与检查线索重新配伍".to_owned()
        };
        if show_hint && p.correct == Some(true) {
            if let Some(plan) = compatible {
                let catalog = if p.data()["department"] == "psychiatry" {
                    drugs()
                } else {
                    prescribing_catalog(p.data()["department"].as_str().unwrap())
                };
                let missing = plan.drugs.iter().filter(|id| !p.drugs.contains(id));
                let names: Vec<_> = missing
                    .filter_map(|id| catalog.iter().find(|d| d["id"] == *id))
                    .filter_map(|d| d["displayName"].as_str())
                    .collect();
                if !names.is_empty() {
                    issue.push_str(&format!("（当前可补齐的游戏方案缺项：{}）", names.join("、")));
                }
            }
        }
        issues.push(issue);
    }

    // Use the catalog's classification: a support/operation item (e.g. a
    // procedural kit) is not automatically a bedside monitor.
    let matches = match_devices(p.data(), required_devices, &p.devices);
    let missing: Vec<_> = matches.missing.iter()
        .filter_map(|id| devices().iter().find(|d| d["id"] == *id))
        .collect();
    for (monitor, label) in [
        (true, "缺少必需的监护类仪器"),
        (false, "缺少必需的其他仪器（支持/操作等）"),
    ] {
        let group: Vec<_> = missing
            .iter()
            .filter(|d| (d["category"] == "监护") == monitor)
            .collect();
        if !group.is_empty() {
            let mut issue = label.to_owned();
            if show_hint {
                let names: Vec<_> = group
                    .iter()
                    .filter_map(|d| d["displayName"].as_str())
                    .collect();
                if !names.is_empty() {
                    issue.push_str(&format!("（{}）", names.join("、")));
                }
            }
            issues.push(issue);
        }
    }
    if issues.is_empty() {
        "所选方案与当前核心病因不符，建议重新核对诊断与检查线索。".into()
    } else {
        format!("{}。", issues.join("；"))
    }
}

// Keep the existing treatment tiers and scores; this classifies display text only.
pub(super) fn device_stage_feedback(c: &V) -> &'static str {
    let required = ids(c, "correctDeviceIds");
    let (mut monitor, mut other) = (false, false);
    for id in required {
        if devices().iter().any(|d| d["id"] == id && d["category"] == "监护") {
            monitor = true;
        } else {
            other = true;
        }
    }
    match (monitor, other) {
        (true, false) => "已完成监护稳定，仍需评估转介",
        (true, true) => "已完成监护与其他仪器处置，仍需评估转介",
        _ => "已完成辅助仪器处置（检查/支持/操作等），仍需评估转介",
    }
}

pub(super) fn no_drug_feedback(c: &V) -> bool {
    c["correctDrugIds"].as_array().is_some_and(|ids| ids.len() == 1 && ids[0] == "no_drug")
}

pub(super) fn device_only_feedback(c: &V) -> bool {
    !regimens::has_medication_route(c)
        && !ids(c, "correctDeviceIds").is_empty()
        && !c["carePlan"].as_array().is_some_and(|plans| !plans.is_empty())
        && !c["wardPlan"].is_object()
}

pub(super) fn completed_treatment_feedback(p: &Patient, penalty: i32, tx_pts: i32) -> String {
    let dx_note = if p.treated_wrong_dx { "；诊断未确认/有误，治疗分折减 15" } else { "" };
    if no_drug_feedback(p.data()) {
        format!("暂不开药方案已选（游戏计分 {tx_pts}/45{dx_note}），仍按本关流程完善检查与专科评估")
    } else if p.data()["treatmentFeedbackKind"] == "support" {
        format!("支持处置完成（游戏阶段，非病因治疗，计 {tx_pts}/45{dx_note}），仍按本关交接要求处理")
    } else if device_only_feedback(p.data()) {
        format!("仪器处置完成（游戏阶段，计 {tx_pts}/45{dx_note}）")
    } else if p.treated_wrong_dx {
        format!("对症改善（非病因治疗：诊断未确认/有误，治疗分折减 15，计 {tx_pts}/45）")
    } else if penalty > 0 {
        format!("病因治疗好转（次选方案 {tx_pts}/45，较一线 -{penalty}）")
    } else {
        format!("病因治疗好转（{tx_pts}/45）")
    }
}

pub(super) fn retained_credit_label(credit: &FirstTreatmentCredit) -> String {
    let diagnosis = if credit.wrong_dx { "（首次治疗时诊断未确认/有误）" } else { "" };
    format!("保留首次治疗得分 {}/45{diagnosis}", credit.score)
}

pub(super) fn credited_episode_status(p: &Patient) -> &'static str {
    if p.outcome == "partial" && p.treatment_tier == "monitoring" && p.ward_monitor_ready() {
        return device_stage_feedback(p.data());
    }
    if !p.treatment_complete() {
        return "当前补救处置未完成";
    }
    if matches!(p.treatment_tier.as_str(), "first_line" | "effective" | "secondary") {
        if !p.treated_wrong_dx {
            return "本次已完成补救处置，补救时诊断已确认，病情已重新稳定";
        }
        return if no_drug_feedback(p.data()) || device_only_feedback(p.data()) || p.data()["treatmentFeedbackKind"] == "support" {
            "本次补救处置已完成，诊断未确认/有误，非病因治疗"
        } else {
            "本次仅对症改善：补救时诊断未确认/有误，非病因治疗"
        };
    }
    "本次已完成补救处置，病情已重新稳定"
}
