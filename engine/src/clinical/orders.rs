//! Ordinary medication and device submission and treatment settlement.
//! Eligibility is queried through the established C1 predicates.
use super::*;

pub(super) fn harmful(p: &Patient) -> i32 {
    let drugs = ids(p.data(), "decoyDrugIds");
    let devices = ids(p.data(), "decoyDeviceIds");
    (p.drugs.iter().filter(|d| drugs.contains(d)).count()
        + p.devices.iter().filter(|d| devices.contains(d)).count()) as i32
}


/// Classification for submitted ordinary drug/device orders. Staged services
/// and ward-plan orders use their own authored gates and never call this path.
enum OrderAssessment {
    Waiting,
    Submitted(AssessedOrder),
}

struct AssessedOrder {
    stage: OrderStage,
    plans: Vec<regimens::ScoredPlan>,
    required_devices: Vec<String>,
    drugs_covered: bool,
    risk: i32,
    extra_devices: i32,
}

enum OrderStage {
    MonitoringOnly { charge_extras: i32, score: i32 },
    Complete(CompleteOrder),
    Partial,
    Incorrect { wrong_drugs: usize },
}

struct CompleteOrder {
    plan: regimens::ScoredPlan,
    wrong_dx: bool,
    helpful_extras: i32,
    extra_drugs: i32,
    extra_nonrisk_devices: i32,
    score: i32,
    reward: TreatmentReward,
}

fn assess_orders(p: &Patient) -> OrderAssessment {
    let c = p.data();
    let plans = regimens::scored_plans(p);
    let required_devices = ids(c, "correctDeviceIds");
    let has_medication = regimens::has_medication_route(c);
    if (has_medication && !p.drugs_confirmed)
        || (!required_devices.is_empty() && !p.devices_confirmed)
    {
        return OrderAssessment::Waiting;
    }
    let risk = harmful(p);
    let device_match = match_devices(c, &required_devices, &p.devices);
    let extra_devices = device_match.extra.len() as i32;
    let drug_plan = plans.iter()
        .filter(|plan| plan.drugs.iter().all(|id| p.drugs.contains(id)))
        .min_by_key(|plan| (plan.penalty, std::cmp::Reverse(plan.drugs.len())));
    let drugs_covered = drug_plan.is_some();
    let complete = drug_plan.filter(|_| device_match.missing.is_empty());
    let stage = if !required_devices.is_empty()
        && !has_medication
        && c["carePlan"].as_array().is_some_and(|plans| !plans.is_empty())
        && complete.is_some()
        && risk == 0
    {
        // Care-only monitoring is an initial stage, not completion. Repeating
        // the same equipment is free; only newly added extras incur that charge.
        let charge_extras = device_match.extra.iter().filter(|id|
            p.treatment_tier != "monitoring" || !p.settled_devices.contains(id)).count() as i32;
        let score = p.first_treatment_credit.as_ref().map_or(25, |credit| credit.score);
        OrderStage::MonitoringOnly { charge_extras, score }
    } else if let Some(plan) = complete {
        let wrong_dx = p.correct != Some(true);
        let decoys = ids(c, "decoyDrugIds");
        let helpful: std::collections::HashSet<&str> = plans.iter()
            .flat_map(|pl| pl.drugs.iter().map(String::as_str))
            .filter(|id| *id != "no_drug" && !decoys.iter().any(|d| d == id))
            .collect();
        let helpful_extras = p.drugs.iter()
            .filter(|d| !plan.drugs.contains(d) && helpful.contains(d.as_str())).count() as i32;
        let extra_drugs = p.drugs.iter().filter(|d|
            !plan.drugs.contains(d)
            && !helpful.contains(d.as_str())
            && !decoys.contains(d)
            && d.as_str() != "no_drug"
        ).count() as i32;
        let charged_drugs = extra_drugs + p.drugs.iter().filter(|d| decoys.contains(d)).count() as i32;
        let risky_devices = ids(c, "decoyDeviceIds");
        let extra_nonrisk_devices = device_match.extra.iter()
            .filter(|d| !risky_devices.contains(d)).count() as i32;
        let score = p.first_treatment_credit.as_ref().map_or_else(
            || assessment::improved_points(plan.tier, wrong_dx, helpful_extras, risk, extra_drugs).score,
            |credit| credit.score,
        );
        // B4: the credited plan, not an extra pill alongside it, determines
        // whether a no-drug disposition earned the existing reward.
        let matched_kind = if plan.drugs.len() == 1 && plan.drugs[0] == "no_drug" {
            MatchedPlanKind::NoDrugDisposition
        } else {
            MatchedPlanKind::Other
        };
        OrderStage::Complete(CompleteOrder {
            plan: plan.clone(), wrong_dx, helpful_extras, extra_drugs,
            extra_nonrisk_devices, score,
            reward: TreatmentReward { extra: charged_drugs + extra_devices, matched_kind },
        })
    } else if risk == 0 && (!p.drugs.is_empty() || !p.devices.is_empty())
        && plans.iter().any(|plan|
            p.drugs.iter().all(|d| plan.drugs.contains(d))
                && device_match.extra.is_empty()
        )
    {
        OrderStage::Partial
    } else {
        // Missing one component is not itself a wrong-drug surcharge.
        let wrong_drugs = plans.iter()
            .map(|plan| p.drugs.iter().filter(|d| !plan.drugs.contains(d)).count())
            .min().unwrap_or(p.drugs.len());
        OrderStage::Incorrect { wrong_drugs }
    };
    OrderAssessment::Submitted(AssessedOrder {
        stage, plans, required_devices, drugs_covered, risk, extra_devices,
    })
}

impl Patient {
    // A former care-only case may already have completed its required monitoring
    // before it gained a prescription route. Count only the same verified devices.
    fn reuse_preconversion_monitoring(&mut self) {
        let c = self.data();
        if self.treatment_tier != "monitoring"
            || self.outcome != "partial"
            || !self.stabilized
            || self.unstable
            || self.correct != Some(true)
            || c["correctDiagnosisId"] != self.diagnosis
            || !self.report.is_null()
            || self.devices_confirmed
            || !self.devices.is_empty()
            || !self.settled_drugs.is_empty()
            || c["wardPlan"].is_object()
            || c["carePlan"].as_array().is_some_and(|rows| !rows.is_empty())
            || !regimens::has_medication_route(c)
        {
            return;
        }
        let needed = ids(c, "correctDeviceIds");
        let device_match = match_devices(c, &needed, &self.settled_devices);
        if !needed.is_empty()
            && needed.len() == self.settled_devices.len()
            && device_match.missing.is_empty() && device_match.extra.is_empty()
        {
            self.devices = device_match.matched;
            self.devices_confirmed = true;
        }
    }

}

impl Game {
    pub(super) fn submit_orders(&mut self, i: usize, kind: &str, choices: Vec<String>) -> Result<ClinicalEffect, String> {
        let overlap = self.overlap_extension(i);
        let p = &mut self.patients[i];
        let c = p.data();
        let cost = {
            if kind == "drug" {
                if !regimens::has_medication_route(c) {
                    return Err("本病例没有用药治疗路线".into());
                }
                if !p.medication_ready() {
                    return Err(format!(
                        "用药前请完成：{}",
                        p.medication_missing().join("、")
                    ));
                }
                if regimens::single_selection(c) {
                    single_choice(&choices)?;
                }
            } else if ids(c, "correctDeviceIds").is_empty() || choices.is_empty() {
                return Err("本病例没有可提交的仪器医嘱".into());
            }
            if p.outcome == "improved" {
                return Err("患者已完成有效治疗".into());
            }
            if kind == "drug" {
                if choices.is_empty() || p.diagnosis.is_empty() {
                    return Err("请先诊断并选择药物".into());
                }
                p.reuse_preconversion_monitoring();
                p.drugs = choices;
                p.drugs_confirmed = true;
            } else {
                p.devices = choices;
                p.devices_confirmed = true;
            }
            p.referral.clear();
            p.clear_feedback(ClinicalFeedbackKind::Treatment);
            // Evaluation can consume the selections, stabilize the patient, or apply
            // a correction. Capture eligibility first but keep ordinary settlement first.
            let eligible = qualifies_rescue_extension(p, kind);
            self.evaluate_orders(i);
            self.grant_rescue_extension(i, eligible, overlap);
            if kind == "drug" {
                5
            } else {
                10
            }
        };
        Ok(ClinicalEffect::Advance(cost))
    }

    fn evaluate_orders(&mut self, i: usize) {
        let OrderAssessment::Submitted(assessment) = assess_orders(&self.patients[i]) else {
            return; // The first of two required modules is not a settlement.
        };
        self.apply_order_assessment(i, assessment);
    }

    fn apply_order_assessment(&mut self, i: usize, assessment: AssessedOrder) {
        let AssessedOrder { stage, plans, required_devices, drugs_covered, risk, extra_devices } = assessment;
        let p = &mut self.patients[i];
        let c = p.data();
        if let OrderStage::MonitoringOnly { charge_extras, score } = &stage {
            if p.critical && !p.stabilized {
                self.stats.stabilized += 1;
            }
            p.stabilized = true;
            p.unstable = false;
            p.resolve_postoperative_instability();
            p.countdown = 0;
            p.outcome = "partial".into();
            self.doctor.excess(&mut self.coins, self.now, p, *charge_extras);
            p.treatment_tier = "monitoring".into();
            p.settled_devices = std::mem::take(&mut p.devices);
            p.devices_confirmed = false;
            p.settled_score = *score;
            let base = if let Some(credit) = &p.first_treatment_credit {
                format!("{}；{}。", device_stage_feedback(c), retained_credit_label(credit))
            } else {
                format!("{}。", device_stage_feedback(c))
            };
            if extra_devices > 0 {
                // The extra-order warning stays relevant even after the later
                // referral. Do not persist the transient "still needs referral" text.
                let warning = order_warnings(0, 0, extra_devices);
                p.clinical_feedback = Some(ClinicalFeedback {
                    kind: ClinicalFeedbackKind::Treatment, text: warning.clone(), hint_text: None,
                });
                self.emit("change", Some(i), format!("{base}{warning}"));
            } else {
                p.clear_feedback(ClinicalFeedbackKind::Treatment);
                self.naiwa_cue("laugh", i);
                self.emit("change", Some(i), base);
            }
            return;
        }
        let mut reward = None;
        let corrective;
        let mut hint_result = None;
        let result = if let OrderStage::Complete(matched) = &stage {
            let plan = &matched.plan;
            let wrong_dx = matched.wrong_dx;
            p.treated_wrong_dx = wrong_dx;
            if p.critical {
                if !p.stabilized {
                    self.stats.stabilized += 1;
                }
                p.countdown = 0;
            } else if c["canBecomeCritical"] == true {
                p.prevented = true;
            }
            p.stabilized = true;
            p.unstable = false;
            p.resolve_postoperative_instability();
            if unstable_face(p) {
                p.face = "F1".into();
            }
            p.outcome = "improved".into();
            p.treatment_tier = plan.tier.into();
            p.harmful = risk;
            p.helpful_extras = matched.helpful_extras;
            p.extras = matched.extra_drugs;
            self.stats.harmful += p.harmful;
            self.stats.extras += p.extras;
            // 沿用原版的复杂度上限，治疗成功只降低一级严重程度。
            p.severity = (p.severity - 1).max(0);
            if !p.drugs.is_empty() || !p.devices.is_empty() {
                p.settled_drugs = p.drugs.clone();
                p.settled_devices = p.devices.clone();
            }
            let tx_pts = matched.score;
            p.settled_score = tx_pts;
            reward = Some(matched.reward);
            let base = if let Some(credit) = &p.first_treatment_credit {
                format!("{}；{}，不重复奖励", credited_episode_status(p), retained_credit_label(credit))
            } else {
                completed_treatment_feedback(p, plan.penalty, tx_pts)
            };
            // Keep existing outcome and score; risk and unnecessary choices are
            // important even when the required combination was present.
            let warning = order_warnings(p.harmful, p.extras, matched.extra_nonrisk_devices);
            corrective = wrong_dx || !warning.is_empty();
            if warning.is_empty() { base } else { format!("{base}。{warning}") }
        } else {
            corrective = true;
            let decoy = risk > 0;
            let extra_warning = if decoy { String::new() } else { order_warnings(0, 0, extra_devices) };
            let clue = if decoy {
                "处方包含不适用或存在风险的药物/仪器，请核对禁忌与适应症。".to_owned()
            } else {
                incomplete_order_clue(
                    p,
                    &plans,
                    drugs_covered,
                    &required_devices,
                    false,
                ) + &extra_warning
            };
            let hint_clue = if !decoy {
                let named = incomplete_order_clue(p, &plans, drugs_covered, &required_devices, true) + &extra_warning;
                (named != clue).then_some(named)
            } else { None };
            if matches!(stage, OrderStage::Partial) {
                p.outcome = "partial".into();
                p.treatment_tier.clear();
                hint_result = hint_clue.map(|hint| format!("治疗不完整 · {hint}"));
                format!("治疗不完整 · {clue}")
            } else {
                self.stats.wrong_treatments += 1;
                self.tx_streak = 0;
                let forgive = matches!(self.difficulty.as_str(), "easy" | "normal")
                    && !p.first_wrong_tx_forgiven;
                p.treatment_tier.clear();
                p.complexity = (p.complexity - if forgive { 4 } else { 12 }).max(-100);
                if p.critical && p.countdown > 0 {
                    let cd = p.countdown;
                    p.countdown = cd.min((cd - if forgive { 5 } else { 20 }).max(5));
                }
                if forgive {
                    p.first_wrong_tx_forgiven = true;
                    p.outcome = "partial".into();
                    self.doctor.adjust(4, 0, -2, -2);
                    hint_result = hint_clue.map(|hint| format!("{hint}（首次调整提醒：病情尚未明显恶化，请按提示修正处方）"));
                    format!("{clue}（首次调整提醒：病情尚未明显恶化，请按提示修正处方）")
                } else {
                    p.outcome = "worsened".into();
                    p.severity = (p.severity + 1).min(5);
                    // 单纯选错仪器不能算错药，缺少联合方案的一部分也不能按错药处罚。
                    let OrderStage::Incorrect { wrong_drugs } = stage else {
                        unreachable!("only an incorrect order reaches worsening");
                    };
                    self.doctor
                        .worsening(&mut self.coins, self.now, p, wrong_drugs, extra_devices);
                    hint_result = hint_clue.map(|hint| format!("治疗后病情加重 · {hint}"));
                    format!("治疗后病情加重 · {clue}")
                }
            }
        };
        if !p.drugs.is_empty() || !p.devices.is_empty() {
            p.settled_drugs = p.drugs.clone();
            p.settled_devices = p.devices.clone();
        }
        if let Some(reward) = reward {
            self.reward_treatment(i, reward);
        }
        let p = &mut self.patients[i];
        p.devices.clear();
        p.drugs.clear();
        p.devices_confirmed = false;
        p.drugs_confirmed = false;
        if corrective {
            self.emit_clinical_feedback(i, ClinicalFeedbackKind::Treatment, result, hint_result, "change");
        } else {
            p.clear_feedback(ClinicalFeedbackKind::Treatment);
            p.clear_feedback(ClinicalFeedbackKind::Referral);
            self.naiwa_cue("laugh", i);
            self.emit("change", Some(i), result);
        }
    }

}

#[cfg(test)]
mod tests {
    use super::*;

    fn chart(id: &str) -> Patient {
        let case = all_cases().iter().position(|c| c["id"] == id).unwrap();
        let c = &all_cases()[case];
        Patient {
            case,
            status: "active".into(),
            slot: "op-01".into(),
            diagnosis: c["correctDiagnosisId"].as_str().unwrap().into(),
            correct: Some(true),
            interviewed: true,
            ..Patient::default()
        }
    }

    fn submitted(p: &Patient) -> AssessedOrder {
        let before = serde_json::to_value(p).unwrap();
        let OrderAssessment::Submitted(result) = assess_orders(p) else {
            panic!("expected a submitted prescription");
        };
        assert_eq!(serde_json::to_value(p).unwrap(), before, "pure assessment must not edit the chart");
        result
    }

    #[test]
    fn pending_modules_partial_combination_and_wrong_order_are_distinct() {
        let mut p = chart("psy_delirium_01");
        let c = p.data();
        let drugs = ids(c, "correctDrugIds");
        assert!(drugs.len() > 1);
        p.drugs = vec![drugs[0].clone()];
        p.drugs_confirmed = true;
        assert!(matches!(assess_orders(&p), OrderAssessment::Waiting));
        p.devices = ids(c, "correctDeviceIds");
        p.devices_confirmed = true;
        let result = submitted(&p);
        assert!(matches!(result.stage, OrderStage::Partial));
        assert_eq!(result.risk, 0);
        p.drugs = vec![ids(c, "decoyDrugIds")[0].clone()];
        let result = submitted(&p);
        assert!(matches!(result.stage, OrderStage::Incorrect { wrong_drugs: 1 }));
        assert_eq!(result.risk, 1);
    }

    #[test]
    fn covered_plan_uses_existing_penalty_then_longest_tiebreak_and_retains_first_credit() {
        let mut p = chart("psy_anxiety_01");
        let c = p.data();
        let original = ids(c, "correctDrugIds");
        p.drugs = original.clone();
        p.devices = ids(c, "correctDeviceIds");
        p.drugs_confirmed = true;
        p.devices_confirmed = true;
        let result = submitted(&p);
        let OrderStage::Complete(matched) = result.stage else { panic!("expected complete") };
        assert_eq!(matched.plan.drugs, original, "equally scored compatible single orders must not supersede the authored combination");
        assert_eq!((matched.plan.penalty, matched.score), (0,45));
        p.first_treatment_credit = Some(FirstTreatmentCredit {score:33,wrong_dx:true});
        let result = submitted(&p);
        let OrderStage::Complete(matched) = result.stage else { panic!("expected complete rescue") };
        assert_eq!(matched.score,33,"first treatment credit is not recomputed");
    }

    #[test]
    fn mixed_no_drug_plan_is_disposition_even_when_a_risky_drug_was_also_selected() {
        let mut p = chart("onc_rectal_01");
        p.drugs = vec!["no_drug".into(),"loperamide".into()];
        p.drugs_confirmed = true;
        let result = submitted(&p);
        let OrderStage::Complete(matched) = result.stage else { panic!("expected matched disposition") };
        assert_eq!(matched.reward, TreatmentReward {extra:1, matched_kind:MatchedPlanKind::NoDrugDisposition});
        assert_eq!((matched.score,result.risk),(35,1));
        p.diagnosis = p.data()["diagnosisOptions"].as_array().unwrap().iter()
            .find(|d|d["id"]!=p.data()["correctDiagnosisId"]).unwrap()["id"].as_str().unwrap().into();
        p.correct = Some(false);
        let result = submitted(&p);
        let OrderStage::Complete(matched) = result.stage else { panic!("expected wrong-diagnosis disposition") };
        assert_eq!(matched.reward.matched_kind,MatchedPlanKind::NoDrugDisposition);
        assert_eq!((matched.score,result.risk),(20,1));
    }

    #[test]
    fn monitoring_only_does_not_award_full_treatment_and_repeated_extra_is_free() {
        let c = all_cases().iter().find(|c| !regimens::has_medication_route(c)
            && !ids(c,"correctDeviceIds").is_empty()
            && c["carePlan"].as_array().is_some_and(|plans|!plans.is_empty())
            && !c["wardPlan"].is_object()).unwrap();
        let mut p = chart(c["id"].as_str().unwrap());
        let needed = ids(c,"correctDeviceIds");
        let decoys = ids(c,"decoyDeviceIds");
        let extra = devices().iter().filter_map(|d|d["id"].as_str())
            .find(|id|!needed.iter().any(|d|d==*id)&&!decoys.iter().any(|d|d==*id)).unwrap();
        p.devices = needed;
        p.devices.push(extra.into());
        p.devices_confirmed = true;
        assert!(matches!(submitted(&p).stage, OrderStage::MonitoringOnly {charge_extras:1,score:25}));
        p.treatment_tier = "monitoring".into();
        p.settled_devices = p.devices.clone();
        assert!(matches!(submitted(&p).stage, OrderStage::MonitoringOnly {charge_extras:0,score:25}));
    }
}
