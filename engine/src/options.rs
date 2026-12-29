use super::*;
use crate::clinical::eligibility::{missing_codes, missing_labels, DrugBlockReason};
use rand::{rngs::StdRng, SeedableRng};

fn choice(row: &V, hint: bool) -> V {
    json!({"id":row["id"],"displayName":row["displayName"],"hint":hint,"description":row["description"].as_str().unwrap_or("")})
}

/// Only these commands validate submitted IDs against ordinary option rows.
/// Other clinical commands have route-specific rules (including corrective
/// success and unsupported-order penalties), not a generic option filter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OrderKind {
    Diagnosis, Drug, Device, Exam, Surgery,
}

impl OrderKind {
    pub(crate) fn from_action(kind: &str) -> Option<Self> {
        match kind {
            "diagnosis" => Some(Self::Diagnosis),
            "drug" => Some(Self::Drug),
            "device" => Some(Self::Device),
            "exam" => Some(Self::Exam),
            "surgery" => Some(Self::Surgery),
            _ => None,
        }
    }
    pub(crate) fn canonicalize(self, choices: &mut [String]) {
        if self == Self::Drug {
            // Treat the documented catalog alias as the same ID before
            // duplicate and availability checks.
            for id in choices {
                if canonical_drug_id(id) != id.as_str() {
                    *id = canonical_drug_id(id).to_owned();
                }
            }
        }
    }
}

/// Ordered ordinary choices shared by the view and command revalidation.
/// Keep these rows distinct from the patient's ability to act right now:
/// historical diagnosis/exam/surgery choices may still be projected off bed.
struct OrderProjection {
    diagnosis: Vec<V>,
    drug: Vec<V>,
    device: Vec<V>,
    exam: Vec<V>,
    surgery: Vec<V>,
    treatment: V,
    drug_block_reason: Option<DrugBlockReason>,
    seed: u64,
}
impl OrderProjection {
    fn rows(&self, kind: OrderKind) -> &[V] {
        match kind {
            OrderKind::Diagnosis => &self.diagnosis,
            OrderKind::Drug => &self.drug,
            OrderKind::Device => &self.device,
            OrderKind::Exam => &self.exam,
            OrderKind::Surgery => &self.surgery,
        }
    }
    fn into_view(self) -> V {
        json!({"diagnosis":self.diagnosis,"drug":self.drug,"device":self.device,
            "surgery":self.surgery,"exam":self.exam,"treatment":self.treatment})
    }
}

impl Game {
    // Build the ordinary option rows exactly once for a given projection.
    // Submission checks consume this same typed representation, rather than
    // serializing and parsing unrelated ward, referral or reassessment metadata.
    fn project_order_choices(&self, p: &Patient) -> OrderProjection {
        let c = p.data();
        let psychiatry = c["department"] == "psychiatry";
        let full_catalog = matches!(self.difficulty.as_str(), "hard" | "hell");
        let show = self.settings["hintsEnabled"] == true || self.tutorial;
        let mut diagnoses: Vec<_> = c["diagnosisOptions"].as_array().unwrap().iter().collect();
        diagnoses.sort_by_key(|o| o["correct"] != true);
        diagnoses.truncate(match self.difficulty.as_str() {
            "easy" => 3,
            "hard" | "hell" => 5,
            _ => 4,
        });
        // 截取后再按患者稳定标识确定性打乱，避免正确答案总排第一，且反复打开顺序不变。
        let seed = c["id"]
            .as_str()
            .unwrap_or("")
            .bytes()
            .chain(p.option_seed_name_bytes())
            .fold(
                (p.legacy_display_index.unwrap_or(p.case) as u64)
                    .wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ (p.variant as u64),
                |acc, b| acc.wrapping_mul(0x100_0000_01b3) ^ u64::from(b),
            );
        diagnoses.sort_by_key(|o| {
            o["id"]
                .as_str()
                .unwrap_or("")
                .bytes()
                .fold(seed ^ 0xcbf2_9ce4_8422_2325, |acc, b| {
                    (acc ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
                })
        });
        let diagnosis:Vec<_>=diagnoses.iter().map(|o|{
 let dept=departments().iter().find(|d|d["id"]==o["primaryDept"]).map(|d|&d["name"]).unwrap_or(&o["primaryDept"]);
 json!({"id":o["id"],"displayName":o["label"],"description":dept,"primaryDept":o["primaryDept"],"hint":show&&o["correct"]==true})
 }).collect();
        // 同一 id 在不同病历中可能指向不同的诊断，以诊断文本汇总可开立的药品。
        let has_drug_route = regimens::has_medication_route(c);
        let staged = c["wardPlan"].is_object();
        let active = p.status == "active"
            && p.surgery_until == 0
            && p.ward_plan_due_at == 0
            && if staged {
                !p.ward_plan_complete()
            } else {
                p.outcome != "improved"
            };
        let mut drug = Vec::new();
        let drug_block_reason = p.drug_block_reason();
        if !psychiatry && drug_block_reason.is_none() {
            let correct = ids(c, "correctDrugIds");
            let decoys = ids(c, "decoyDrugIds");
            let specialty = has_specialty(c);
            let catalog = prescribing_catalog(c["department"].as_str().unwrap());
            let alternatives: Vec<_> = if specialty {
                regimens::scored_plans(p).into_iter().flat_map(|plan| plan.drugs).collect()
            } else { vec![] };
            let offered_catalog = || catalog.iter().filter(|d| {
                let id = d["id"].as_str().unwrap();
                canonical_drug_id(id) == id
            });
            for d in offered_catalog() {
                let id = d["id"].as_str().unwrap();
                let needed = correct.iter().any(|s| s == id);
                if id == "no_drug" && !needed {
                    continue;
                }
                if full_catalog || needed || decoys.iter().any(|s| s == id) || alternatives.iter().any(|s| s == id) {
                    drug.push(choice(d, show && needed && p.correct == Some(true)));
                }
            }
            if !full_catalog {
                for d in offered_catalog() {
                    if drug.len() >= 6 {
                        break;
                    }
                    if d["harmful"] != true && !drug.iter().any(|item| item["id"] == d["id"]) {
                        drug.push(choice(d, false));
                    }
                }
                drug.sort_by_key(|item| {
                    item["id"]
                        .as_str()
                        .unwrap()
                        .bytes()
                        .fold(seed, |n, b| n.wrapping_mul(31).wrapping_add(u64::from(b)))
                });
            }
            drug.sort_by_key(|item| item["hint"] != true);
        } else if let Some(selected) = diagnoses
            .iter()
            .find(|o| drug_block_reason.is_none() && o["id"] == p.diagnosis)
        {
            let correct = regimens::primary_plans(p)
                .into_iter()
                .flatten()
                .collect::<Vec<_>>();
            // Current eligible alternatives may be highlighted, but never a draft plan.
            let mut common_ids = Vec::new();
            for row in cases() {
                if row["diagnosisOptions"].as_array().unwrap().iter().any(|o| {
                    o["id"] == row["correctDiagnosisId"] && o["label"] == selected["label"]
                }) {
                    common_ids.extend(ids(row, "correctDrugIds"));
                }
            }
            common_ids.retain(|id| !regimens::restricted_drug(c, id));
            common_ids.extend(
                correct
                    .iter()
                    .filter(|id| show || !regimens::restricted_drug(c, id))
                    .cloned(),
            );
            if show {
                common_ids.extend(
                    regimens::scored_plans(p)
                        .into_iter()
                        .flat_map(|plan| plan.drugs),
                );
            }
            for id in common_ids {
                if drug.iter().any(|d: &V| d["id"] == id) {
                    continue;
                }
                if let Some(d) = drugs().iter().find(|d| d["id"] == id) {
                    drug.push(choice(
                        d,
                        show && p.correct == Some(true) && correct.contains(&id),
                    ));
                }
            }
            // 其他组保留新药库与兼容药，不因缺少评分规则而禁用。
            let common: std::collections::HashSet<_> = drug
                .iter_mut()
                .map(|row| {
                    row["common"] = true.into();
                    row["id"].as_str().unwrap().to_owned()
                })
                .collect();
            for row in drugs() {
                if !common.contains(row["id"].as_str().unwrap()) {
                    let mut item = choice(row, false);
                    item["common"] = false.into();
                    drug.push(item);
                }
            }
        }
        // A tutorial demonstrates one valid regimen, never the union of alternatives.
        if self.tutorial && p.correct == Some(true) && !staged && !drug.is_empty() {
            if let Some(plan) = regimens::scored_plans(p).into_iter().min_by_key(|plan| plan.penalty) {
                for row in &mut drug {
                    row["hint"] = plan.drugs.iter().any(|id| row["id"] == *id).into();
                }
                drug.sort_by_key(|row| row["hint"] != true);
            }
        }
        let needed = ids(c, "correctDeviceIds");
        let mut device: Vec<_> = needed
            .iter()
            .filter_map(|id| devices().iter().find(|d| d["id"] == *id))
            .map(|d| choice(d, show))
            .collect();
        if active && !needed.is_empty() {
            device.extend(
                devices()
                    .iter()
                    .filter(|d| {
                        !matches!(
                            d["id"].as_str(),
                            Some("mect_device" | "rtms_device" | "light_therapy_box")
                        )
                    })
                    .filter(|d| !needed.iter().any(|id| d["id"] == *id))
                    .take(if !psychiatry && full_catalog {
                        usize::MAX
                    } else {
                        5.min(6usize.saturating_sub(device.len()))
                    })
                    .map(|d| choice(d, false)),
            );
            if psychiatry {
                device.shuffle(&mut StdRng::seed_from_u64(seed ^ 0xd3));
            } else {
                device.sort_by_key(|item| {
                    item["id"]
                        .as_str()
                        .unwrap()
                        .bytes()
                        .fold(seed, |n, b| n.wrapping_mul(31).wrapping_add(u64::from(b)))
                });
            }
        } else {
            device.clear();
        }
        let plan = surgery_plan(c);
        let mut surgery: Vec<_> = surgery_choices(c)
            .into_iter()
            .map(|s| choice(s, show && plan["correctId"] == s["id"]))
            .collect();
        let hash = c["baseCaseId"]
            .as_str()
            .unwrap_or("")
            .bytes()
            .fold(0usize, |a, b| (a * 31 + b as usize) % 997);
        if !surgery.is_empty() {
            let offset = hash % surgery.len();
            surgery.rotate_left(offset);
        }
        let authored = c["exams"].as_array().unwrap();
        let explicit = authored.iter().any(|e| e["recommended"] == true);
        let mut exam = checks_for(&self.department).clone();
        exam.retain(|e| exam_available_for_case(c, e["id"].as_str().unwrap_or_default()));
        for e in &mut exam {
            let id = e["id"].as_str().unwrap_or_default();
            let standardized = is_standardized_scale(id);
            let workup = counts_as_workup(c, id);
            e["standardizedScale"] = standardized.into();
            e["countsAsWorkup"] = workup.into();
            e["hint"] = V::Bool(
                show && authored.iter().any(|a| {
                    a["id"] == e["id"]
                        && a["recommended"] != false
                        && (!explicit || a["recommended"] == true)
                }),
            );
            e["minutes"] = self
                .exam_minutes(e["timeCost"].as_i64().unwrap() as i32)
                .into();
            if let Some(pending) = p.pending_exams.iter().find(|pending| e["id"] == pending.id) {
                e["dueAt"] = pending.due_at.into();
            }
        }
        exam.sort_by_key(|v| v["hint"] != true);
        let level = self.skills.intuition;
        if level > 0 {
            let eligible = exam.iter_mut().filter(|e| {
                e["dueAt"].is_null() && !p.exams.iter().any(|done| done["id"] == e["id"])
            });
            let recommended: Vec<_> = authored
                .iter()
                .filter_map(|row| row["id"].as_str().map(str::to_owned))
                .collect();
            skills::highlight(eligible, &recommended, level, seed, |id| {
                is_recommended_exam(c, id)
            });
            if p.correct == Some(true) {
                if let Some(plan) = regimens::primary_plans(p).first() {
                    // 联合用药只取一种，替代方案和明确有害项都不放入干扰池。
                    let excluded: std::collections::HashSet<_> = regimens::scored_plans(p)
                        .into_iter()
                        .flat_map(|plan| plan.drugs)
                        .chain(ids(c, "decoyDrugIds"))
                        .collect();
                    skills::highlight(&mut drug, plan, level, seed / 100, |id| {
                        excluded.contains(id)
                    });
                }
            }
        }
        let can_order_drug = !drug.is_empty();
        let drug_block_reason = (!can_order_drug)
            .then(|| drug_block_reason.unwrap_or(DrugBlockReason::NoOptions));
        let requirements = p.medication_requirements();
        let treatment = json!({
            "hasDrugRoute": has_drug_route,
            "hasDeviceRoute": !needed.is_empty(),
            "canOrderDrug": can_order_drug,
            "drugBlockReason": drug_block_reason.map(DrugBlockReason::code),
            "canOrderDevice": !device.is_empty(),
            "canOrderConsult": staged && active && !p.diagnosis.is_empty(),
            "requiresReview": regimens::requires_review(c),
            "selectionMode": if regimens::single_selection(c) { "single" } else { "multiple" },
            "missing": missing_labels(&requirements),
            "missingCodes": missing_codes(&requirements),
            "note": if show { regimens::medication_note(c) } else { None }
        });
        OrderProjection {diagnosis, drug, device, exam, surgery, treatment, drug_block_reason, seed}
    }

    pub(crate) fn validate_order_choices(&self, p: &Patient, kind: OrderKind, choices: &[String]) -> Result<(), String> {
        let projected = self.project_order_choices(p);
        if kind == OrderKind::Drug {
            if let Some(reason) = projected.drug_block_reason {
                return Err(reason.order_error(p));
            }
        }
        let available = projected.rows(kind);
        for (n, id) in choices.iter().enumerate() {
            if choices[..n].contains(id) || !available.iter().any(|v| v["id"] == *id) {
                return Err("选项重复或不可用".into());
            }
        }
        Ok(())
    }

    pub(crate) fn options(&self, p: &Patient) -> V {
        let c = p.data();
        let psychiatry = c["department"] == "psychiatry";
        let show = self.settings["hintsEnabled"] == true || self.tutorial;
        let projected = self.project_order_choices(p);
        let seed = projected.seed;
        let mut result = projected.into_view();
        result["physicalExamMinutes"] = self.minutes(crate::clinical::PHYSICAL_EXAM_BASE_MINUTES).into();
        result["surgeryPrepMinutes"] = self.minutes(crate::clinical::SURGERY_PREP_BASE_MINUTES).into();
        if c["interview"].is_object() {
            result["interviewMinutes"] = self.minutes(5).into();
        }
        if let Some(rows) = c["carePlan"].as_array().filter(|rows| !rows.is_empty()) {
            result["careMinutes"] = self.minutes(10).into();
            let requirements = p.referral_missing_requirements();
            result["careRequirements"] = json!({
                "missing": missing_labels(&requirements),
                "missingCodes": missing_codes(&requirements)
            });
            let mut ordered: Vec<_> = rows.iter().collect();
            ordered.shuffle(&mut StdRng::seed_from_u64(seed ^ 0xca));
            result["care"] = json!(ordered
                .into_iter()
                .map(|o| json!({
                    "id":o["id"], "label":o["label"], "hint":show && o["correct"]==true
                }))
                .collect::<Vec<_>>());
        } else if psychiatry {
            result["careFallback"] = true.into();
            result["care"] = json!([{"id":clinical::UNPLANNED_REFERRAL,"label":"安排专科评估转介","hint":false}]);
        }
        let review = &c["reassessment"];
        if let Some(rows) = review["options"].as_array() {
            let requirements = p.reassessment_missing_requirements();
            let missing = missing_labels(&requirements);
            let codes = missing_codes(&requirements);
            result["reassessment"] = if !p.diagnosis.is_empty() && p.reassessment_result.is_null() {
                let choices: Vec<_> = rows
                    .iter()
                    .map(|o| json!({"id":o["id"],"label":o["label"]}))
                    .collect();
                json!({"missing":missing,"missingCodes":codes,"choices":choices,"situation":missing.is_empty().then(|| &review["situation"])})
            } else {
                json!({"missing":missing,"missingCodes":codes})
            };
        } else if psychiatry && !c["wardPlan"].is_object() {
            result["reassessment"] = json!({"fallback":true,"missing":[],"missingCodes":[],"choices":[
                {"id":clinical::UNPLANNED_OBSERVATION,"label":"安排留观复评"}
            ]});
        }
        let plan = &c["wardPlan"];
        if plan.is_object() {
            let requirements = p.ward_plan_missing_requirements();
            let missing = missing_labels(&requirements);
            let codes = missing_codes(&requirements);
            let complete = p.ward_plan_complete();
            result["wardPlan"] = if p.ward_plan_due_at > 0 {
                json!({"missing":missing,"missingCodes":codes,"complete":false,"until":p.ward_plan_due_at})
            } else if !p.diagnosis.is_empty() && !complete {
                let choices: Vec<_> = plan["options"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|row| {
                        let mut item = json!({"id":row["id"],"label":row["label"],"group":row["group"],"durationMin":row["durationMin"]});
                        if plan["combination"] == true {
                            item["requiresReview"] = json!(row["requiresExamIds"].as_array().is_some_and(|ids| ids.iter().any(|id| !p.exams.iter().any(|e| e["id"] == *id))));
                            item["needsIcu"] = json!(row["role"] == "adjunct");
                        }
                        if self.tutorial {
                            item["hint"] = (row["points"] == 10 || (row["group"] == "care"
                                && row["points"].as_i64().unwrap_or_default() > 0)).into();
                        }
                        item
                    })
                    .collect();
                json!({"situation":missing.is_empty().then(|| &plan["situation"]),"choices":choices,"missing":missing,"missingCodes":codes,"complete":complete,
                    "combination":plan["combination"]==true,"incompatiblePairs":plan["incompatiblePairs"],"priorDrugs":p.ward_prior_drugs()})
            } else {
                json!({"missing":missing,"missingCodes":codes,"complete":complete})
            };
        }
        result
    }
    pub fn view(&self) -> V {
        self.render_state(true)
    }

    pub(crate) fn render_state(&self, include_catalogs: bool) -> V {
        let mut state = serde_json::to_value(self).unwrap();
        state["outpatientCapacity"] = self.outpatient_capacity().into();
        state["streaks"] = json!({"diagnosis":self.diag_streak, "treatment":self.tx_streak});
        state["feedback"] = json!(self.last_feedback_events);
        state["naiwa_events"] = if include_catalogs { json!([]) } else { json!(self.naiwa_events) };
        state["effects"] = self.doctor.effects();
        state["intuitionChance"] = json!(skills::INTUITION_CHANCE);
        state["skillCosts"] = json!({"insight":skills::COSTS, "proficiency":skills::COSTS,
            "intuition":&skills::COSTS[..usize::from(skills::INTUITION_MAX)]});
        state["failureReason"] = if self.phase != "fail" {
            V::Null
        } else if self.doctor.exhausted() {
            "stress".into()
        } else {
            "deaths".into()
        };
        if include_catalogs {
            state["cases"] = json!(all_cases());
            state["departments"] = json!(departments());
            state["drugs"] = json!(display_drugs());
            state["devices"] = json!(devices());
            state["surgeries"] = json!(all_surgeries());
            state["abbreviations"] = json!(abbreviations());
        }
        state["checks"] = json!(checks_for(&self.department));
        state["options"] = V::Array(self.patients.iter().map(|p| self.options(p)).collect());
        // Only existing state-admission blockers are projected. An unblocked
        // action is not a promise that its eventual choices/requirements pass.
        state["patientActionBlocks"] = V::Array(self.patients.iter().enumerate().map(|(i, p)| {
            let mut blocked = serde_json::Map::new();
            for kind in ["interview", "physical", "insight", "exam", "diagnosis", "drug",
                "device", "consult", "surgery", "admit", "expedite", "transfer", "care",
                "ward_plan", "reassess", "discharge"] {
                if let Some(reason) = self.patient_action_block(i, p, kind) {
                    blocked.insert(kind.into(), reason.message().into());
                }
            }
            V::Object(blocked)
        }).collect());
        state["waitBlockReason"] = self.standby_horizon().err().into();
        let mut tips = Vec::new();
        for p in &self.patients {
            let tip = &p.data()["handoffTip"];
            if tip.is_string() && !tips.contains(tip) {
                tips.push(tip.clone());
            }
            if tips.len() == 3 {
                break;
            }
        }
        state["tips"] = V::Array(tips);
        state
    }
}
