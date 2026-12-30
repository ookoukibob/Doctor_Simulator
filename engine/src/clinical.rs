use super::*;

pub(crate) mod eligibility;
mod assessment;
mod device_requirements;
use device_requirements::match_devices;
mod feedback;
mod rewards;
mod discharge;
mod rescue;
mod diagnosis;
mod services;
mod ward;
mod surgery;
mod orders;
mod disposition;
use diagnosis::diagnosis;
use orders::harmful;
use rewards::{MatchedPlanKind, TreatmentReward};
use rescue::qualifies_rescue_extension;

use assessment::{assessment, treatment_score, unstable_face};
#[cfg(test)]
use assessment::{completeness, workup_penalty};
use feedback::{
    completed_treatment_feedback, credited_episode_status, device_only_feedback,
    device_stage_feedback, incomplete_order_clue, no_drug_feedback, order_warnings,
    retained_credit_label,
};

pub(super) const UNPLANNED_REFERRAL: &str = "unplanned_referral";
pub(super) const WARD_DRUG_REDIRECT: &str = "普通用药不适用于本阶段，请通过「留观处置」开具用药。";
pub(super) const UNPLANNED_OBSERVATION: &str = "unplanned_observation";
// Share the same base prices between commands and their UI quotes.
pub(crate) const PHYSICAL_EXAM_BASE_MINUTES: i32 = 10;
pub(crate) const SURGERY_PREP_BASE_MINUTES: i32 = 10;
fn number(value: &V) -> i32 {
    value.as_i64().unwrap_or_default() as i32
}

// A command either settled immediately or requests exactly one ordinary work
// advance. Diagnosis uses its distinct Activity and surgery charges only its
// preparation inside the owning handler; no second advance may be added.
enum ClinicalEffect {
    Immediate,
    Advance(i32),
}

fn single_choice(choices: &[String]) -> Result<&str, String> {
    match choices {
        [id] => Ok(id.as_str()),
        _ => Err("请选择一项".into()),
    }
}

impl Game {
    pub(crate) fn clinical(
        &mut self,
        i: usize,
        kind: &str,
        choices: Vec<String>,
    ) -> Result<(), String> {
        let ward = self.patients[i].data()["wardPlan"].is_object();
        let effect = match kind {
            "interview" => self.interview(i, choices)?,
            "care" => self.open_referral(i, choices)?,
            "reassess" => self.reassess(i, choices)?,
            "physical" => self.physical_exam(i)?,
            "exam" => return self.examine(i, choices),
            "diagnosis" => self.confirm_diagnosis(i, choices)?,
            "consult" if !ward => self.ordinary_consult(i, choices)?,
            "ward_plan" => self.start_ward_plan(i, choices)?,
            "drug" if ward => return Err(WARD_DRUG_REDIRECT.into()),
            "device" | "consult" if ward => self.ward_monitor_or_consult(i, kind, choices)?,
            "drug" | "device" => self.submit_orders(i, kind, choices)?,
            "surgery" => self.schedule_surgery(i, choices)?,
            "admit" | "expedite" => self.admit_patient(i, kind, choices)?,
            "transfer" => self.transfer_patient(i)?,
            "discharge" => {
                self.discharge(i, true);
                ClinicalEffect::Immediate
            }
            _ => return Err("未知诊疗操作".into()),
        };
        if let ClinicalEffect::Advance(cost) = effect {
            self.advance(cost, false);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod treatment_feedback_tests;

#[cfg(test)]
mod feedback_state_tests;

#[cfg(test)]
mod catalog_feedback_tests;

#[cfg(test)]
mod referral_timing_tests;

#[cfg(test)]
mod rescue_extension_tests;

#[cfg(test)]
mod ordinary_consult_tests;

#[cfg(test)]
mod surgical_relapse_tests;

#[cfg(test)]
mod eligibility_tests;
