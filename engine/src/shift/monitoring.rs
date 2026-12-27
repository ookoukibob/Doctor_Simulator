//! Post-discharge monitoring and follow-up visits. The timeline supplies the
//! actual elapsed clock; this module determines whether monitoring is still
//! active, records a return, and hands the returning chart to placement.
use super::*;

const FOLLOWUP_MARKER: &str = "（复诊）";

fn numbered_followup(name: &str) -> Option<(&str, u32)> {
    let (base, suffix) = name.rsplit_once("（复诊）·第")?;
    let digits = suffix.strip_suffix('次')?;
    let count = digits.parse::<u32>().ok()?;
    (!base.is_empty() && !base.ends_with(FOLLOWUP_MARKER)
        && count >= 2 && count.to_string() == digits).then_some((base, count))
}

// Keep separate ledger names for successive scheduled visits. Only a trailing
// game-generated marker (or marker plus canonical visit number) is parsed.
fn next_followup_name(name: &str) -> String {
    if let Some((base, count)) = numbered_followup(name) {
        return format!("{base}{FOLLOWUP_MARKER}·第{}次", count.saturating_add(1));
    }
    let mut base = name;
    let mut previous = 0u32;
    while let Some(rest) = base.strip_suffix(FOLLOWUP_MARKER) {
        base = rest;
        previous += 1;
    }
    if previous == 0 {
        format!("{name}{FOLLOWUP_MARKER}")
    } else {
        format!("{base}{FOLLOWUP_MARKER}·第{}次", previous + 1)
    }
}

impl Patient {
    // The historic option shuffle included the name. Preserve its byte stream
    // for numbered follow-ups so this display cleanup cannot reshuffle choices
    // or change deterministic hints. No extra seed/name is persisted. Bound
    // the derived iterator for implausible externally rewritten ordinals.
    pub(crate) fn option_seed_name_bytes(&self) -> impl Iterator<Item = u8> + '_ {
        let (base, count) = numbered_followup(&self.name)
            .filter(|(_, count)| *count <= u32::from(u16::MAX))
            .unwrap_or((self.name.as_str(), 0));
        base.bytes().chain(FOLLOWUP_MARKER.bytes().cycle().take(count as usize * FOLLOWUP_MARKER.len()))
    }

    pub(super) fn scheduled_followup_due(&self, end: i32) -> Option<i32> {
        (self.status == "discharged" && !self.followup_done && self.followup > 0 && self.followup <= end)
            .then_some(self.followup)
    }

    fn has_active_monitor(&self) -> bool {
        self.status == "discharged" && self.monitor["active"] == true
    }

    /// Assess once per action, but not later than the monitor's expiry.
    pub(super) fn monitor_checkpoint(&self, start: i32, end: i32) -> Option<i32> {
        if !self.has_active_monitor() {
            return None;
        }
        let window = self.monitor["windowMinutes"].as_i64().unwrap_or(0).max(0);
        let discharged = self.monitor["dischargedAt"].as_i64().unwrap_or(i64::from(start));
        let at = discharged.saturating_add(window).max(i64::from(start));
        Some(at.min(i64::from(end)) as i32)
    }
}

impl Game {
    pub(super) fn try_followup(&mut self, i: usize) {
        let p = &self.patients[i];
        if p.scheduled_followup_due(self.now).is_none() {
            return;
        }
        if self.overtime || self.now >= self.end {
            self.patients[i].followup_done = true;
        } else if p.monitor["active"] != true {
            self.followup(i, self.now);
        }
    }

    fn followup(&mut self, i: usize, at: i32) {
        let allow_critical = self.critical_slot_free();
        let windows = self.critical_windows();
        let p = &mut self.patients[i];
        p.followup_done = true;
        if p.monitor["triggered"] == true {
            return;
        }
        let ward = p.critical
            || p.severity >= 3
            || matches!(p.face.as_str(), "F3" | "F4" | "F5" | "F6" | "F7");
        let critical = allow_critical && (p.critical || p.severity >= 5);
        let mut prior_exams = p.prior_exams.clone();
        for id in p.exams.iter().filter_map(|e| e["id"].as_str()) {
            if is_recommended_exam(p.data(), id) && !prior_exams.iter().any(|done| done == id) {
                prior_exams.push(id.to_owned());
            }
        }
        let mut visit = Patient {
            prior_exams,
            diag_rewarded: p.diag_rewarded,
            first_wrong_tx_forgiven: p.first_wrong_tx_forgiven,
            prior_success: p.prior_success || p.outcome == "improved" || p.first_treatment_credit.is_some(),
            case: p.case,
            name: next_followup_name(&p.name),
            age: p.age,
            visit: at,
            spawn: at,
            face: p.face.clone(),
            complexity: p.complexity,
            severity: p.severity.max(2),
            needs_admission: ward,
            deterioration: 50.,
            progression: (p.data()["deteriorationInterval"].as_f64().unwrap_or(50.) * 0.8).max(20.),
            ..Patient::default()
        };
        if critical { visit.begin_critical_episode(windows.for_case(visit.data())); }
        self.place(visit, false, false);
    }

    pub(super) fn sync_monitor_to_clock(&mut self, i: usize) {
        let m = &self.patients[i].monitor;
        let discharge = m["dischargedAt"].as_i64().unwrap_or(i64::from(self.now)) as i32;
        let accounted = m["elapsedMinutes"].as_i64().unwrap_or(0).max(0) as i32;
        self.tick_discharged(i, self.now.saturating_sub(discharge).saturating_sub(accounted));
    }

    pub(crate) fn tick_discharged(&mut self, i: usize, delta: i32) {
        let p = &self.patients[i];
        if !p.has_active_monitor() {
            return;
        }
        let discharged = p.monitor["dischargedAt"]
            .as_i64()
            .unwrap_or(self.now as i64) as i32;
        let elapsed = delta.min(self.now - discharged);
        if elapsed <= 0 || !self.monitor_triggered(i, elapsed) {
            return;
        }
        // 本次离院监测与复诊共用同一患者记录。触发返院时只重置床位、计时和病情。
        let allow_critical = self.critical_slot_free();
        let slot = self.free_slot(false, false);
        let windows = self.critical_windows();
        let p = &mut self.patients[i];
        let m = &p.monitor;
        let base = m["baselineComplexity"]
            .as_i64()
            .unwrap_or(p.complexity as i64) as i32;
        let current = m["currentComplexity"]
            .as_i64()
            .unwrap_or((base - 10) as i64) as i32;
        p.complexity = current.min(base - 4).max(-100);
        p.severity = tier(p.complexity).max(m["currentSeverityTier"].as_i64().unwrap_or(0) as i32);
        let current_critical = m["currentCritical"] == true;
        p.reopen_credited_treatment();
        // A completed or failed referral from an earlier visit is history,
        // not a pending assessment for this new return.
        p.referral.clear();
        // The completed visit's orders remain in its discharge report. Start a
        // fresh submission on the same chart without inheriting those orders.
        p.settled_drugs.clear();
        p.settled_devices.clear();
        p.drugs.clear();
        p.devices.clear();
        p.drugs_confirmed = false;
        p.devices_confirmed = false;
        if p.data()["wardPlan"].is_object() && p.first_treatment_credit.is_none() {
            // The return is a new treatment attempt. Keep the previous discharge report,
            // but do not let an old plan lock or score the new round.
            p.outcome.clear();
            p.ward_plan_result = V::Null;
            p.settled_score = 0;
        } else if p.first_treatment_credit.is_none()
            && p.treatment_tier != "monitoring_interrupted"
            && matches!(p.outcome.as_str(), "partial" | "worsened")
        {
            // Old incomplete orders have been cleared for this returned visit.
            // Keep their discharge report, not a stale current-treatment hint.
            p.outcome.clear();
            p.treatment_tier.clear();
            p.settled_score = 0;
        }
        p.stabilized = false;
        // This is a new return episode: it must qualify under the current shift's gate.
        p.critical_handoff = None;
        if allow_critical && (current_critical || p.severity >= 5) {
            p.begin_critical_episode(windows.for_case(p.data()));
        } else {
            p.critical = false;
            p.countdown = 0;
            p.unstable = true;
        }
        let faces = &p.data()["faceProgression"];
        p.face = faces[usize::from(p.severity < 4)]
            .as_str()
            .or(faces[0].as_str())
            .map(str::to_owned)
            .unwrap_or_else(|| format!("F{}", p.severity));
        p.status = if slot.is_some() { "active" } else { "waiting" }.into();
        p.clinical_feedback = None;
        p.slot = slot.unwrap_or_default();
        p.followup_done = true;
        p.followup = 0;
        p.returns += 1;
        p.spawn = self.now;
        p.wait = 0;
        p.deterioration = if p.critical { 35. } else { 45. };
        self.stats.returns += 1;
        let message = format!(
            "病情恶化返院 · 基础分 -50（复杂度 {} → {}）",
            base, p.complexity
        );
        self.emit("return_urgent", Some(i), message);
    }

}
