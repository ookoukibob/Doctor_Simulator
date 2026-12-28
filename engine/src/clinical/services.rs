//! Off-bed examination and referral initiation and event settlement.
//! Zero-time departure and actual due-time return continue to use T2 placement.
use super::*;

impl Game {
    pub(super) fn open_referral(&mut self, i: usize, choices: Vec<String>) -> Result<ClinicalEffect, String> {
        let p = &mut self.patients[i];
        let c = p.data();
        let id = single_choice(&choices)?;
        if id == UNPLANNED_REFERRAL
            && !c["carePlan"]
                .as_array()
                .is_some_and(|rows| !rows.is_empty())
        {
            self.tx_streak = 0;
            self.reject_unsupported_order(i, "评估转介", ClinicalFeedbackKind::Referral);
            return Ok(ClinicalEffect::Immediate);
        }
        let option = c["carePlan"]
            .as_array()
            .and_then(|rows| rows.iter().find(|o| o["id"] == id))
            .ok_or("无效的转介方案")?;
        if p.outcome == "improved" {
            return Err("已完成治疗，不能重复转介结算".into());
        }
        let requirements = p.referral_missing_requirements();
        if let Some(reason) = eligibility::missing_labels(&requirements).first() {
            return Err((*reason).into());
        }
        let id = option["id"].as_str().unwrap().to_owned();
        let due_at = self.now + self.minutes(10);
        self.patients[i].clear_feedback(ClinicalFeedbackKind::Referral);
        self.patients[i].pending_referral = Some(PendingReferral { id, due_at });
        self.leave_for_service(i, "referring");
        self.emit("referral", Some(i), "已开具转介，患者离床前往评估".into());
        Ok(ClinicalEffect::Immediate)
    }

    /// Checks and referrals are off-bed services during the same visit.
    fn leave_for_service(&mut self, i: usize, status: &str) {
        let p = &mut self.patients[i];
        p.exam_from_ward = p.slot.starts_with("wd-");
        p.status = status.into();
        p.slot.clear();
        if self.now >= self.end {
            self.register_exam_followthrough();
            self.finish_empty_overtime();
        } else {
            self.assign_waiting();
        }
    }

    pub(crate) fn settle_referral(&mut self, i: usize) {
        let p = &mut self.patients[i];
        let Some(pending) = p.pending_referral.take() else { return };
        if p.status != "referring" { return; }
        let option = p.data()["carePlan"].as_array().and_then(|rows| rows.iter().find(|o| o["id"] == pending.id));
        if let Some(option) = option {
            p.referral = option["label"].as_str().unwrap_or_default().into();
            if option["correct"] == true {
                p.clear_feedback(ClinicalFeedbackKind::Referral);
                // 走非药物路线时只结算本次评估，不把之前的失败医嘱当作有效处方。
                if p.treatment_tier != "monitoring" {
                    p.clear_feedback(ClinicalFeedbackKind::Treatment);
                    p.settled_devices.clear();
                }
                p.outcome = "improved".into();
                p.treatment_tier = "referral".into();
                p.treated_wrong_dx = false;
                p.drugs.clear();
                p.devices.clear();
                p.settled_drugs.clear();
                p.drugs_confirmed = false;
                p.devices_confirmed = false;
                if p.critical && !p.stabilized {
                    self.stats.stabilized += 1;
                }
                p.stabilized = true;
                p.unstable = false;
                p.resolve_postoperative_instability();
                p.countdown = 0;
                p.severity = (p.severity - 1).max(0);
                p.settled_score = treatment_score(p).0;
                self.reward_treatment(i, TreatmentReward::service());
                self.naiwa_cue("laugh", i);
                self.emit("change", Some(i), "评估转介完成".into());
            } else {
                self.stats.wrong_treatments += 1;
                self.tx_streak = 0;
                self.corrective(i, ClinicalFeedbackKind::Referral, "转介方向不符，可重新选择".into());
            }
        }
        let p = &mut self.patients[i];
        p.status = "waiting".into();
        p.referral_returning = true;
        p.return_queue_due = Some(pending.due_at);
        p.spawn = self.now;
        p.wait = 0;

    }

    pub(super) fn examine(&mut self, i: usize, choices: Vec<String>) -> Result<(), String> {
        let mut pending = Vec::new();
        let p = &self.patients[i];
        for id in choices {
            if p.exams.iter().any(|e| e["id"] == id)
                || p.pending_exams.iter().any(|e| e.id == id)
                || pending.iter().any(|e: &PendingExam| e.id == id)
            {
                continue;
            }
            let check = checks_for(&self.department)
                .iter()
                .find(|e| e["id"] == id && exam_available_for_case(p.data(), &id))
                .ok_or("未知检查项目")?;
            pending.push(PendingExam {
                id,
                due_at: self.now + self.exam_minutes(number(&check["timeCost"])),
            });
        }
        if !pending.is_empty() {
            let p = &mut self.patients[i];
            if p.pending_exams.is_empty() {
                p.exam_batch_done.clear();
            }
            p.pending_exams.extend(pending);
            self.leave_for_service(i, "examining");
        }
        Ok(())
    }

    pub(crate) fn settle_exams(&mut self, i: usize, due_at: i32) {
        let p = &mut self.patients[i];
        if !matches!(p.status.as_str(), "active" | "waiting" | "examining") {
            p.pending_exams.clear();
            p.exam_batch_done.clear();
            return;
        }
        let mut due = Vec::new();
        p.pending_exams.retain(|exam| {
            if exam.due_at <= due_at {
                due.push(exam.clone());
                false
            } else {
                true
            }
        });
        due.sort_by_key(|exam| exam.due_at);
        let c = p.data();
        let mut names = Vec::new();
        for exam in due {
            if p.exams.iter().any(|e| e["id"] == exam.id) {
                continue;
            }
            let Some(check) = checks_for(&self.department)
                .iter()
                .find(|e| e["id"] == exam.id)
            else {
                continue;
            };
            p.exams.push(json!({"id":exam.id,"result":completed_exam_report(exam_result(c,&exam.id)),
                "timeCost":check["timeCost"],"displayName":check["displayName"],"completedAt":exam.due_at}));
            let name = check["displayName"].as_str().unwrap_or_default();
            names.push(name);
            if is_recommended_exam(c, &exam.id) && !p.prior_exams.contains(&exam.id) {
                self.doctor.exam(&mut self.coins, exam.due_at, p, name);
            }
            let initial = number(&c["complexityProgression"][0]);
            let recommended_done = p
                .exams
                .iter()
                .filter_map(|e| e["id"].as_str())
                .filter(|id| is_recommended_exam(c, id))
                .count();
            if is_recommended_exam(c, &exam.id)
                && recommended_done > 2
                && initial != 0
                && p.complexity > initial
            {
                p.complexity = initial.max(-100);
                p.face = c["faceProgression"][1]
                    .as_str()
                    .unwrap_or(&p.face)
                    .to_owned();
            }
        }
        for name in names {
            if !name.is_empty() && !p.exam_batch_done.iter().any(|n| n == name) {
                p.exam_batch_done.push(name.to_owned());
            }
        }
        let returning = p.status == "examining" && p.pending_exams.is_empty();
        if returning {
            p.status = "waiting".into();
            p.exam_returning = true;
            p.return_queue_due = Some(due_at);
            p.spawn = self.now;
            p.wait = 0;

        }
    }

}

// A completed order has a returned report, but that does not guarantee that
// the underlying simulated measurement or sample exists. Keep specific
// unavailable-result reasons and never manufacture a value from another test.
fn completed_exam_report(report: String) -> String {
    const UNAVAILABLE: &str = "【游戏模拟检查·未实施或未出值】";
    const RETURNED_NO_VALUE: &str = "【游戏模拟检查·已回报无值】";
    const GENERIC: &str = "本关未安排该项检查，没有可判读结果；未查不等于阴性。";
    const MISSING_VALUE: &str = "本场景未配置可判读的模拟结果；无值不等于阴性。";
    let Some(body) = report.strip_prefix(UNAVAILABLE) else {
        return report;
    };
    if let Some(label) = body.strip_suffix(GENERIC) {
        format!("{RETURNED_NO_VALUE}{label}{MISSING_VALUE}")
    } else {
        format!("{RETURNED_NO_VALUE}{body}")
    }
}
