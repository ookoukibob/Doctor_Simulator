//! Observation plan initiation, prerequisites, monitoring, consultation and reassessment.
//! Delayed plan settlement retains its authored scoring and bed ownership.
use super::*;

impl Patient {
    fn ward_penalize(&mut self, count: i32) {
        self.ward_order_penalty = (self.ward_order_penalty + count * 3).min(30);
    }

    // Preserve actually attempted medication choices across ward-plan retries,
    // including old saves without an explicit cumulative list.
    pub(crate) fn ward_prior_drugs(&self) -> Vec<String> {
        let mut prior = ids(&self.ward_plan_result, "administeredDrugs");
        let options = &self.data()["wardPlan"]["options"];
        for id in ids(&self.ward_plan_result, "choices") {
            if options.as_array().is_some_and(|rows| rows.iter().any(|o| o["id"] == id && o["group"] == "drug"))
                && !prior.contains(&id) {
                prior.push(id);
            }
        }
        prior
    }
}

impl Game {
    pub(super) fn reassess(&mut self, i: usize, choices: Vec<String>) -> Result<ClinicalEffect, String> {
        let p = &mut self.patients[i];
        let c = p.data();
        let cost = {
            let id = single_choice(&choices)?;
            if id == UNPLANNED_OBSERVATION
                && !c["reassessment"].is_object()
                && !c["wardPlan"].is_object()
            {
                self.reject_unsupported_order(i, "留观", ClinicalFeedbackKind::Reassessment);
                return Ok(ClinicalEffect::Immediate);
            }
            let option = c["reassessment"]["options"]
                .as_array()
                .and_then(|rows| rows.iter().find(|o| o["id"] == id))
                .ok_or("无效的复评方案")?;
            if !p.reassessment_result.is_null() {
                return Err("留观复评已提交".into());
            }
            if p.diagnosis.is_empty() {
                return Err("请先开具诊断".into());
            }
            if !p.reassessment_requirements().is_empty() {
                self.corrective(i, ClinicalFeedbackKind::Reassessment,
                    "复评条件未齐，本次不计分，完成后可重试。".into());
                return Ok(ClinicalEffect::Immediate);
            }
            let points = number(&option["points"]);
            p.reassessment_result = json!({"label":option["label"],"points":points});
            self.stats.completeness_score += points;
            let text = format!("留观复评 · 当班基础分 +{points}");
            if points < 10 {
                self.corrective(i, ClinicalFeedbackKind::Reassessment, text);
            } else {
                p.clear_feedback(ClinicalFeedbackKind::Reassessment);
                self.emit("change", Some(i), text);
            }
            5
        };
        Ok(ClinicalEffect::Advance(cost))
    }

    pub(super) fn start_ward_plan(&mut self, i: usize, choices: Vec<String>) -> Result<ClinicalEffect, String> {
        let p = &mut self.patients[i];
        let c = p.data();
        let plan = &c["wardPlan"];
        let options = plan["options"].as_array().ok_or("本病例没有留观处置")?;
        if p.ward_plan_complete() {
            return Err("已完成留观处置".into());
        }
        if p.diagnosis.is_empty() {
            return Err("请先开具诊断".into());
        }
        let mut duration = 0;
        for (n, id) in choices.iter().enumerate() {
            if choices[..n].contains(id) {
                return Err("选项重复".into());
            }
            let row = options
                .iter()
                .find(|row| row["id"] == *id)
                .ok_or("未知留观医嘱")?;
            // Concurrent game orders reserve the bed until the longest order is finished.
            duration = duration.max(number(&row["durationMin"]).max(1));
        }
        if !p.ward_plan_requirements().is_empty() {
            self.corrective(i, ClinicalFeedbackKind::Ward,
                "留观处置条件未齐，本次不计分，完成后可重试。".into());
            return Ok(ClinicalEffect::Immediate);
        }
        if duration == 0 {
            return Err("至少选择一项留观处置".into());
        }
        if plan["combination"] == true {
            let prior = p.ward_prior_drugs();
            let selected_or_prior = |id: &str| choices.iter().chain(prior.iter()).any(|x| x == id);
            if plan["incompatiblePairs"].as_array().is_some_and(|pairs| pairs.iter().any(|pair|
                pair.as_array().is_some_and(|ids| ids.len() == 2 && ids.iter().any(|id| id.as_str().is_some_and(|id| choices.iter().any(|choice| choice == id))) && ids.iter().all(|id| id.as_str().is_some_and(selected_or_prior))))) {
                return Err("存在互斥医嘱：本病例禁止普萘洛尔与右美托咪定同轮或接续叠加，请调整后重试。".into());
            }
            for row in options.iter().filter(|o| choices.iter().any(|id| o["id"] == *id) && o["role"] == "adjunct") {
                let reviewed = ids(row, "requiresExamIds").iter().all(|id| p.exams.iter().any(|e| e["id"] == *id));
                if !reviewed || !choices.iter().any(|id| id == "icu") {
                    return Err("辅助医嘱须先完成临床复评，并选择 ICU 专科监护；血清素水平不是用药前提。".into());
                }
            }
        }
        p.clear_feedback(ClinicalFeedbackKind::Ward);
        p.ward_plan_due_at = self.now + duration;
        p.ward_plan_orders = choices;
        self.register_exam_followthrough();
        self.emit(
            "change",
            Some(i),
            format!("留观处置开始，预计 {duration} 分钟，期间保留床位"),
        );
        Ok(ClinicalEffect::Immediate)
    }

    pub(super) fn ward_monitor_or_consult(&mut self, i: usize, kind: &str, choices: Vec<String>) -> Result<ClinicalEffect, String> {
        let night = self.level % 2 == 0;
        let p = &mut self.patients[i];
        let c = p.data();
        let cost = {
            if p.ward_plan_complete() {
                return Err("已完成留观处置".into());
            }
            match kind {
                "device" => {
                    if choices.is_empty() {
                        return Err("请选择仪器".into());
                    }
                    let needed = ids(c, "correctDeviceIds");
                    let device_match = match_devices(c, &needed, &choices);
                    let unexpected = device_match.extra.len() as i32;
                    p.ward_penalize(unexpected);
                    if device_match.missing.is_empty() {
                        if p.critical && !p.stabilized {
                            self.stats.stabilized += 1;
                        }
                        p.stabilized = true;
                        p.unstable = false;
                        p.resolve_postoperative_instability();
                        p.countdown = 0;
                        p.outcome = "partial".into();
                        p.treatment_tier = "ward_monitoring".into();
                        p.treated_wrong_dx = false;
                        p.settled_devices = choices;
                        p.settled_score = treatment_score(p).0;
                        if unexpected == 0 {
                            p.clear_feedback(ClinicalFeedbackKind::Ward);
                            self.naiwa_cue("laugh", i);
                            self.emit("change", Some(i), "首诊监护已完成，仍需留观治疗。".into());
                        } else {
                            self.corrective(i, ClinicalFeedbackKind::Ward, format!(
                                "首诊监护已完成；额外仪器 {unexpected} 项已扣分，仍需留观治疗。"));
                        }
                    } else {
                        self.corrective(i, ClinicalFeedbackKind::Ward,
                            if unexpected == 0 {
                                "监护仪器未选全，仍可补齐。".into()
                            } else {
                                format!("监护未完成；不适用仪器 {unexpected} 项已扣分。")
                            });
                    }
                    10
                }
                _ => {
                    let id = single_choice(&choices)?;
                    if p.diagnosis.is_empty()
                        || !departments()
                            .iter()
                            .any(|dept| dept["id"] == id && dept["id"] != self.department)
                    {
                        return Err("请先诊断并选择可会诊的科室".into());
                    }
                    if ids(c, "wardConsultDeptIds").iter().any(|dept| dept == id) {
                        if !p.consulted {
                            p.consulted = true;
                            self.stats.consults += 1;
                        }
                        p.clear_feedback(ClinicalFeedbackKind::Consult);
                        self.emit("change", Some(i), "会诊意见已记录；仍需在留观处置中选择实际方案。".into());
                    } else {
                        p.ward_penalize(1);
                        self.corrective(i, ClinicalFeedbackKind::Consult, "会诊科室不适合本次处置，已扣分。".into());
                    }
                    if night {
                        25
                    } else {
                        20
                    }
                }
            }
        };
        Ok(ClinicalEffect::Advance(cost))
    }

    pub(crate) fn settle_ward_plan(&mut self, i: usize) {
        let p = &mut self.patients[i];
        p.ward_plan_due_at = 0;
        let choices = std::mem::take(&mut p.ward_plan_orders);
        if p.status != "active" || !p.slot.starts_with("wd-") {
            return;
        }
        let Some(options) = p.data()["wardPlan"]["options"].as_array() else {
            return;
        };
        let selected: Vec<_> = choices
            .iter()
            .filter_map(|id| options.iter().find(|row| row["id"] == *id))
            .collect();
        let meds: Vec<_> = selected
            .iter()
            .filter(|row| row["group"] == "drug")
            .collect();
        let combination = p.data()["wardPlan"]["combination"] == true;
        let (medication, medication_complete, invalid_count) = if combination {
            let sedatives: Vec<_> = meds.iter().filter(|row| row["role"] == "sedation").collect();
            let bp = meds.iter().any(|row| row["role"] == "bp_control");
            let invalid = meds.iter().filter(|row| row["role"] == "avoid").count() as i32
                + if sedatives.len() > 1 { sedatives.len() as i32 } else { 0 };
            if invalid > 0 {
                (0, false, invalid)
            } else {
                // The 10-point game rubric is divided between symptom and BP
                // control. Adjuncts neither add points nor replace required care.
                let symptom = sedatives.first().map_or(0, |row| (number(&row["points"]) - 4).max(0));
                (symptom + if bp { 4 } else { 0 }, sedatives.len() == 1 && bp, 0)
            }
        } else {
            let score = if meds.len() == 1 { number(&meds[0]["points"]) } else { 0 };
            (score, score > 0, if score == 0 { meds.len() as i32 } else { 0 })
        };
        let care: i32 = selected
            .iter()
            .filter(|row| row["group"] == "care")
            .map(|row| number(&row["points"]))
            .sum();
        let labels: Vec<_> = selected.iter().map(|row| row["label"].clone()).collect();
        if invalid_count > 0 { p.ward_penalize(invalid_count); }
        let mut administered = p.ward_prior_drugs();
        for row in &meds {
            if let Some(id) = row["id"].as_str() {
                if !administered.iter().any(|x| x == id) { administered.push(id.to_owned()); }
            }
        }
        let legacy_already_counted =
            p.outcome == "improved" && p.treatment_tier == "first_line" && !p.treated_wrong_dx;
        p.ward_plan_result =
            json!({"medication":medication,"care":care,"labels":labels,"choices":choices,"administeredDrugs":administered});
        let complete = medication_complete && care == 10 && p.ward_plan_requirements().is_empty();
        if complete {
            p.outcome = "improved".into();
            p.treatment_tier = "ward_treatment".into();
        } else {
            p.outcome = "partial".into();
        }
        p.settled_score = treatment_score(p).0;
        if complete && !legacy_already_counted {
            self.reward_treatment(i, TreatmentReward::service());
        }
        let status = if complete {
            "留观治疗完成，病情已稳定"
        } else {
            "留观方案未完成，可调整后重试"
        };
        let mut text = format!("{status}：用药 {medication}/10 · 处置 {care}/10");
        if combination && invalid_count > 0 {
            text.push_str("；不适用或同类重复医嘱不计用药分，并计入处罚。");
        } else if combination && !medication_complete {
            text.push_str("；请按复评补全症状控制及血压管理，辅助医嘱不额外加分。");
        } else if !combination && meds.len() > 1 {
            text.push_str("；留观用药仅可选择一种。");
        } else if medication == 0 && !meds.is_empty() {
            text.push_str("；所选留观用药未取得有效分。");
        }
        if complete {
            if invalid_count == 0 {
                self.naiwa_cue("laugh", i);
            }
            self.patients[i].clear_feedback(ClinicalFeedbackKind::Ward);
            self.emit("change", Some(i), text);
        } else {
            self.corrective(i, ClinicalFeedbackKind::Ward, text);
        }
    }

}
