//! Read-only treatment and diagnostic completeness scoring. The clinical chart
//! owns recorded treatment credit; the discharge action consumes this report.
use super::*;

impl Patient {
    pub(super) fn treatment_complete(&self) -> bool {
        if self.data()["wardPlan"].is_object() {
            self.ward_plan_complete()
        } else {
            self.outcome == "improved"
        }
    }
}

/// Existing improved-treatment point components. Ordinary order assessment
/// and later chart/receipt projections use the same integer calculation.
pub(super) struct ImprovedPoints {
    tier_penalty: i32,
    helpful_bonus: i32,
    deduction: i32,
    pub(super) score: i32,
}

pub(super) fn improved_points(
    tier: &str,
    wrong_dx: bool,
    helpful_extras: i32,
    harmful: i32,
    extras: i32,
) -> ImprovedPoints {
    let tier_penalty = if tier == "secondary" { 10 } else { 0 };
    let dx_penalty = if wrong_dx { 15 } else { 0 };
    let helpful_bonus = (helpful_extras * 2).min(5);
    let deduction = (harmful * 10).min(20) + (extras * 3).min(9);
    let floor = if wrong_dx || tier_penalty > 0 { 10 } else { 20 };
    let base = (45 - tier_penalty - dx_penalty + helpful_bonus).min(45);
    ImprovedPoints { tier_penalty, helpful_bonus, deduction, score: (base - deduction).max(floor) }
}

pub(super) fn treatment_score(p: &Patient) -> (i32, &'static str) {
    if let Some(credit) = &p.first_treatment_credit {
        return (credit.score, credited_episode_status(p));
    }
    if p.data()["wardPlan"].is_object() {
        let monitor = if p.ward_monitor_ready() { 25 } else { 0 };
        let followup =
            number(&p.ward_plan_result["medication"]) + number(&p.ward_plan_result["care"]);
        return (
            (monitor + followup).clamp(0, 45),
            "首诊监护与留观处置分阶段计分",
        );
    }
    if p.outcome == "partial" && matches!(p.treatment_tier.as_str(), "monitoring" | "monitoring_interrupted") {
        return (25, if p.treatment_tier == "monitoring" && p.ward_monitor_ready() {
            device_stage_feedback(p.data())
        } else {
            "先前监护已计分；需重新落实床旁监护后再转介"
        });
    }
    if p.outcome == "improved" {
        let points = improved_points(&p.treatment_tier, p.treated_wrong_dx, p.helpful_extras, p.harmful, p.extras);
        let ImprovedPoints { tier_penalty, helpful_bonus, deduction, score } = points;
        let label = if no_drug_feedback(p.data()) {
            if p.treated_wrong_dx {
                "暂不开药方案 · 诊断未确认/有误（基础分折减 -15）；后续检查与评估仍按本关流程"
            } else if deduction > 0 {
                "暂不开药方案 · 含多余/不适用医嘱；后续检查与专科评估仍按本关流程"
            } else {
                "暂不开药方案 · 后续检查与专科评估仍按本关流程"
            }
        } else if p.data()["treatmentFeedbackKind"] == "support" {
            if p.treated_wrong_dx {
                "支持处置 · 非病因治疗（诊断未确认/有误，基础分折减 -15）"
            } else if deduction > 0 {
                "支持处置 · 游戏阶段方案已完成（非病因治疗；含多余/不适用医嘱）"
            } else {
                "支持处置 · 游戏阶段方案已完成（非病因治疗）"
            }
        } else if device_only_feedback(p.data()) {
            if p.treated_wrong_dx {
                "仪器处置 · 游戏阶段方案已完成（诊断未确认/有误，基础分折减 -15）"
            } else if deduction > 0 {
                "仪器处置 · 游戏阶段方案已完成（含多余/不适用医嘱）"
            } else {
                "仪器处置 · 游戏阶段方案已完成"
            }
        } else if p.treated_wrong_dx {
            "对症改善（非病因治疗：诊断未确认/有误，基础分折减 -15，不计入病因治疗正确）"
        } else {
            match (tier_penalty > 0, deduction > 0, helpful_bonus > 0) {
                (false, false, false) => "病因治疗 · 治疗完整正确",
                (false, false, true) => "病因治疗 · 治疗完整正确（含有效协同用药）",
                (false, true, _) => "病因治疗 · 治疗有效（含多余用药/仪器）",
                (true, false, false) => "病因治疗 · 非一线/次选方案有效（-10）",
                (true, false, true) => "病因治疗 · 非一线/次选方案有效（含有效辅助加分）",
                (true, true, _) => "病因治疗 · 非一线/次选方案有效（-10，含多余用药/仪器）",
            }
        };
        return (score, label);
    }
    if p.drugs_confirmed || p.devices_confirmed {
        let devices = ids(p.data(), "correctDeviceIds");
        let device_hits = match_devices(p.data(), &devices, &p.devices).matched.len();
        let points = regimens::scored_plans(p)
            .iter()
            .map(|plan| {
                let hits =
                    plan.drugs.iter().filter(|id| p.drugs.contains(id)).count() + device_hits;
                let total = plan.drugs.len() + devices.len();
                if total == 0 {
                    0
                } else {
                    let raw = (25.0 * hits as f64 / total as f64).round() as i32;
                    (raw - if plan.penalty > 0 { 5 } else { 0 }).max(0)
                }
            })
            .max()
            .unwrap_or(0);
        if points == 0 {
            return (0, "已开立但未命中有效治疗");
        }
        return (
            (points - harmful(p) * 10).clamp(0, 25),
            "仅完成部分用药/仪器治疗",
        );
    }

    (
        0,
        if p.outcome == "worsened" {
            "治疗方案有误导致病情加重"
        } else if p.outcome == "partial" {
            "治疗不完整（少开药物或仪器）"
        } else {
            "未完成有效治疗"
        },
    )
}

const FREE_WORKUP_EXAMS: usize = 2;

pub(super) fn workup_count(p: &Patient) -> usize {
    p.exams
        .iter()
        .filter_map(|exam| exam["id"].as_str())
        .filter(|id| counts_as_workup(p.data(), id))
        .collect::<std::collections::HashSet<_>>()
        .len()
}

pub(super) fn workup_penalty(count: usize) -> i32 {
    (count.saturating_sub(FREE_WORKUP_EXAMS).min(5) * 2) as i32
}

// 门诊按原推荐清单结算；病房出院统一结算完整度（不扣未收治惩罚）。
#[cfg(test)]
pub(super) fn completeness(p: &Patient) -> V {
    assessment(p, true)
}

// 好转时尚未做离院决定，只有门诊结算才能判定是否遗漏收治。
pub(super) fn assessment(p: &Patient, leaving: bool) -> V {
    let c = p.data();
    let exams = c["exams"].as_array().unwrap();
    let total = exams.len();
    let psychiatry = c["department"] == "psychiatry";
    let matched = exams
        .iter()
        .filter(|exam| p.exams.iter().any(|done| done["id"] == exam["id"]))
        .count();
    let exam_score = if total == 0 || (psychiatry && matched > 0) {
        20
    } else {
        ((20 * matched + total / 2) / total) as i32
    };
    let mut details = if total == 0 {
        "本病例无推荐检查".to_owned()
    } else if !psychiatry {
        format!("完成 {matched}/{total} 项推荐检查")
    } else if matched > 0 {
        "已完成至少一项推荐检查，未做其余推荐项不扣分".to_owned()
    } else {
        "未完成任何推荐检查，检查项计 0/20 分".to_owned()
    };
    let extra_count = workup_count(p);
    if extra_count > 0 {
        details.push_str(&format!("；额外排查 {extra_count} 项"));
    }
    let label = diagnosis(p)
        .and_then(|o| o["label"].as_str())
        .unwrap_or(&p.diagnosis);
    let (dx, dx_status) = match p.correct {
        Some(true) => (25, format!("正确（{label}）")),
        Some(false) => (0, format!("诊断有误（{label}）")),
        None => (0, "未开具诊断".into()),
    };
    let (tx, tx_status) = treatment_score(p);
    let mut penalties = Vec::new();
    if p.ward_order_penalty > 0 {
        penalties
            .push(json!({"reason":"留观病例不适用或多余的医嘱","points":p.ward_order_penalty}));
    }
    let extra_penalty = workup_penalty(extra_count);
    if extra_penalty > 0 {
        penalties.push(json!({"reason":format!("额外排查 {extra_count} 项，超过 {FREE_WORKUP_EXAMS} 项免扣额度"),"points":extra_penalty}));
    }
    if leaving {
        if p.outcome != "improved" {
            if p.critical && !p.stabilized {
                penalties.push(json!({"reason":"危重患者未稳定即结束诊断","points":30}));
            } else if p.critical {
                penalties.push(json!({"reason":"危重患者稳定后未收治入院","points":15}));
            } else if p.needs_admission {
                if !p.stabilized {
                    penalties.push(json!({"reason":"需住院患者未收治入院","points":25}));
                } else {
                    penalties.push(json!({"reason":"建议收治入院却直接离院","points":15}));
                }
            }
        }
        if !p.consulted
            && c["diagnosisOptions"]
                .as_array()
                .unwrap()
                .iter()
                .any(|d| d["correct"] == true && d["primaryDept"] != c["department"])
        {
            penalties.push(json!({"reason":"跨科病例未完成会诊","points":15}));
        }
    }
    let physical = if !psychiatry && p.physical { 10 } else { 0 };
    let raw_max = if psychiatry { 90 } else { 100 };
    let raw = tx + dx + exam_score + physical;
    let base = (raw * 100 + raw_max / 2) / raw_max;
    let penalty: i32 = penalties.iter().map(|p| number(&p["points"])).sum();
    let score = (base - penalty).clamp(0, 100);
    let (grade, level, rating) = match score {
        90.. => ("优秀", "excellent", 8),
        80.. => ("良好", "good", 4),
        70.. => ("存在不足", "warn", -4),
        50.. => ("存在遗漏", "warn", -8),
        _ => ("严重遗漏", "danger", -14),
    };
    // Take the same explicit deduction from the shift score even if the adjusted
    // patient score stays within the same grade. Do not also lower its band reward.
    let points = match (base - (penalty - extra_penalty)).clamp(0, 100) {
        90.. => 40,
        80.. => 20,
        70.. => -20,
        50.. => -40,
        _ => -70,
    } - extra_penalty;
    let referral = p.treatment_tier == "referral";
    let tx_detail = if let Some(credit) = &p.first_treatment_credit {
        format!("{tx_status}；{}", retained_credit_label(credit))
    } else if referral {
        format!("已完成转介 · {}", p.referral)
    } else if c["wardPlan"].is_object() {
        let medication = number(&p.ward_plan_result["medication"]);
        let care = number(&p.ward_plan_result["care"]);
        format!(
            "首诊监护 {} / 25；留观用药 {medication} / 10；留观处置 {care} / 10",
            tx - medication - care
        )
    } else {
        tx_status.to_owned()
    };
    let mut report = json!({"patientName":p.name,"caseTitle":c["title"],"totalScore":score,"baseScore":base,"rawScore":raw,"rawMax":raw_max,
        "penaltyTotal":penalty,"grade":grade,"gradeLevel":level,"ratingDelta":rating,"scoreDelta":points,
        "breakdown":[
            {"key":"treatment","label":if referral {"评估转介"}else{"用药 / 仪器治疗"},"score":tx,"max":45,"detail":tx_detail},
            {"key":"diagnosis","label":"临床诊断","score":dx,"max":25,"detail":dx_status},
            {"key":"exams","label":"辅助检查","score":exam_score,"max":20,"detail":details}
        ],"penalties":penalties});
    if !psychiatry {
        report["breakdown"].as_array_mut().unwrap().push(json!({
            "key":"physical", "label":"体格检查", "score":physical, "max":10,
            "detail":if p.physical { "已完成查体" } else { "未进行查体" }
        }));
    }
    report
}

pub(super) fn unstable_face(p: &Patient) -> bool {
    matches!(p.face.as_str(), "F3" | "F4" | "F5" | "F6" | "F7") || (p.face == "F8" && !p.stabilized)
}
