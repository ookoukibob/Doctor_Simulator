//! Temporary stabilization extension qualification and application. The
//! selected orders are judged before settlement; the credit is only applied
//! after settlement if the original critical clock is still active.
use super::*;

const RESCUE_EXTENSION_MINUTES: i32 = 10;
const OVERLAPPING_HELL_RESCUE_MINUTES: i32 = 20;
const OVERLAPPING_REVIEW_RESCUE_MINUTES: i32 = 25;

fn active_rescue_window(p: &Patient) -> bool {
    p.status == "active" && !p.slot.is_empty() && p.critical && !p.stabilized && p.countdown > 0
}

pub(super) fn qualifies_rescue_extension(p: &Patient, kind: &str) -> bool {
    !p.critical_rescue_extension_used && clean_rescue_module(p, kind)
}

fn clean_rescue_module(p: &Patient, kind: &str) -> bool {
    let c = p.data();
    if !active_rescue_window(p)
        || p.correct != Some(true)
        || c["correctDiagnosisId"] != p.diagnosis
        || c["wardPlan"].is_object()
        || !regimens::has_medication_route(c)
        || harmful(p) != 0
    {
        return false;
    }

    let devices = ids(c, "correctDeviceIds");
    let matches = match_devices(c, &devices, &p.devices);
    if devices.is_empty() || !matches.extra.is_empty() {
        return false;
    }
    match kind {
        "drug" if p.drugs_confirmed && !p.drugs.is_empty() => {
            // A pending device selection may only be a clean subset of the required set.
            if p.devices_confirmed && matches.missing.is_empty() {
                return false;
            }
        }
        "device" if p.devices_confirmed && matches.missing.is_empty() => {}
        _ => return false,
    }

    // A device does not require the medication interview. For a device-only submission,
    // inspect the route that would be available after review without unlocking drugs
    // or using a projected plan to validate any already selected medication.
    let device_before_review =
        kind == "device" && !p.drugs_confirmed && p.drugs.is_empty() && !p.medication_ready();
    let plans = if device_before_review {
        let reviewed = Patient { interviewed: true, ..p.clone() };
        regimens::scored_plans(&reviewed)
    } else {
        regimens::scored_plans(p)
    };
    plans.iter().any(|plan| {
        !plan.drugs.is_empty()
            && !plan.drugs.iter().any(|id| id == "no_drug")
            && match kind {
                "drug" => p.drugs.len() == plan.drugs.len()
                    && plan.drugs.iter().all(|d| p.drugs.contains(d)),
                _ if p.drugs_confirmed => !p.drugs.is_empty() && p.drugs.len() < plan.drugs.len()
                    && p.drugs.iter().all(|d| plan.drugs.contains(d)),
                _ => p.drugs.is_empty(),
            }
    })
}

// A mandatory review is additional work only when there is no authored
// alternate treatment route that can stop the critical clock.
fn forced_joint_route(p: &Patient) -> bool {
    let c = p.data();
    regimens::has_medication_route(c)
        && !ids(c, "correctDeviceIds").is_empty()
        && !c["wardPlan"].is_object()
        && !c["carePlan"].as_array().is_some_and(|rows| !rows.is_empty())
        // An added supplemental procedure is not a replacement for the
        // original drug/device stabilization path and must not remove its
        // previously earned overlap extension.
        && (surgery_plan(c)["correctId"].is_null() || surgery_plan(c)["supplemental"] == true)
        && p.correct == Some(true)
        && c["correctDiagnosisId"] == p.diagnosis
        && diagnosis(p).is_some_and(|d| d["primaryDept"] == c["department"])
}

fn runnable_rescue_window(p: &Patient) -> bool {
    active_rescue_window(p) && p.surgery_until == 0 && p.ward_plan_due_at == 0
}

// The peer's first module must still be on the chart, not a historical
// settled order or a partial/wrong replacement of an earlier correct order.
fn still_has_earned_first_module(p: &Patient) -> bool {
    p.critical_rescue_extension_used
        && p.critical_rescue_extension_minutes == RESCUE_EXTENSION_MINUTES
        && forced_joint_route(p)
        && ((p.drugs_confirmed && !p.devices_confirmed && p.devices.is_empty()
            && clean_rescue_module(p, "drug"))
            || (p.devices_confirmed && !p.drugs_confirmed && p.drugs.is_empty()
                && clean_rescue_module(p, "device")))
}

impl Game {
    pub(super) fn overlap_extension(&self, i: usize) -> Option<i32> {
        if !matches!(self.difficulty.as_str(), "hard" | "hell") {
            return None;
        }
        let p = &self.patients[i];
        if !runnable_rescue_window(p) || !forced_joint_route(p) {
            return None;
        }
        let mut peers = self.patients.iter().enumerate()
            .filter(|(j, peer)| *j != i && runnable_rescue_window(peer));
        let (_, peer) = peers.next()?;
        if peers.next().is_some() || !still_has_earned_first_module(peer) {
            return None;
        }
        let pair = [p.data(), peer.data()];
        if pair.iter().all(|c| regimens::requires_review(c) && c["interview"].is_object()) {
            Some(OVERLAPPING_REVIEW_RESCUE_MINUTES)
        } else if self.difficulty == "hell" && pair.iter().all(|c|
            !regimens::requires_review(c) && c["department"] != "psychiatry")
        {
            // Earliest last submission is minute 55. A 40 + 20 window
            // leaves one five-minute margin, with death still winning ties.
            Some(OVERLAPPING_HELL_RESCUE_MINUTES)
        } else {
            None
        }
    }

    pub(super) fn grant_rescue_extension(&mut self, i: usize, eligible: bool, overlap: Option<i32>) {
        let p = &mut self.patients[i];
        if eligible && active_rescue_window(p) {
            p.critical_rescue_extension_used = true;
            let minutes = overlap.unwrap_or(RESCUE_EXTENSION_MINUTES);
            p.critical_rescue_extension_minutes = minutes;
            p.countdown = p.countdown.saturating_add(minutes);
            self.emit("change", Some(i), format!(
                "病情暂时稳定，抢救时间 +{minutes} 分钟（仍需完成治疗）"
            ));
        }
    }
}
