//! Per-visit treatment credit and the Game-side reward/penalty decisions.
//! The doctor module owns the existing ledger amounts and morale accounting.
use super::*;

const UNSUPPORTED_ORDER_POINTS: i32 = 25;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MatchedPlanKind {
    NoDrugDisposition,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct TreatmentReward {
    pub(super) extra: i32,
    pub(super) matched_kind: MatchedPlanKind,
}

impl TreatmentReward {
    pub(super) fn service() -> Self {
        Self { extra: 0, matched_kind: MatchedPlanKind::Other }
    }
}

impl Patient {
    pub(crate) fn reopen_credited_treatment(&mut self) {
        if self.outcome == "improved" {
            self.first_treatment_credit.get_or_insert(FirstTreatmentCredit {
                score: self.settled_score,
                wrong_dx: self.treated_wrong_dx,
            });
        } else if self.first_treatment_credit.is_none() {
            // A completed monitoring stage retains its stage points, but is no
            // longer a current prerequisite after a new deterioration.
            if self.outcome == "partial" && self.treatment_tier == "monitoring" {
                self.treatment_tier = "monitoring_interrupted".into();
            }
            return;
        }
        self.outcome = "relapsed".into();
        self.treatment_tier.clear();
        self.referral.clear();
        self.ward_plan_result = V::Null;
        // Settled orders are chart history, not currently submitted orders.
        self.drugs.clear();
        self.devices.clear();
        self.drugs_confirmed = false;
        self.devices_confirmed = false;
    }
}

impl Game {
    pub(super) fn streak_hit(&mut self, i: usize, diagnosis: bool) {
        let (counter, track, label) = if diagnosis {
            (&mut self.diag_streak, "diagnosis", "诊断")
        } else {
            (&mut self.tx_streak, "treatment", "治疗")
        };
        *counter = counter.saturating_add(1);
        let count = *counter;
        if count > 0 && count % 3 == 0 {
            let name = &self.patients[i].name;
            let hold = diagnosis && self.stats.correct_treatments == 0 && self.stats.successful_surgeries == 0;
            let reason = format!("诊疗顺手 · {label} {count} 连击");
            if diagnosis {
                self.doctor.add_diagnosis_income(&mut self.coins, self.now, name, reason, 20, true, hold);
            } else {
                self.doctor.record_flat(&mut self.coins, self.now, name, reason, 20);
            }
            self.doctor.adjust(-8, 0, 0, 5);
            let mut event = json!({
                "kind":"streak_bonus", "track":track, "count":count,
                "coinsDelta":if hold {0} else {20}, "stressDelta":-8, "patient":i
            });
            if hold { event["pendingCoins"] = 20.into(); }
            self.last_feedback_events.push(event);
        }
    }

    pub(super) fn reward_treatment(&mut self, i: usize, reward: TreatmentReward) {
        let TreatmentReward { extra, matched_kind } = reward;
        let p = &self.patients[i];
        if p.first_treatment_credit.is_some() {
            // A repeat rescue can incur ordinary excess-order costs, but never
            // a second correct-treatment count, coin/streak or doctor-state bonus.
            self.doctor.excess(&mut self.coins, self.now, p, extra);
            return;
        }
        if !p.treated_wrong_dx {
            self.stats.correct_treatments += 1;
            self.doctor.settle_diagnosis(&mut self.coins, self.now, true);
        }
        let score = number(&assessment(p, false)["totalScore"]);
        self.doctor.success(&mut self.coins, self.now, p, score, extra, matched_kind == MatchedPlanKind::NoDrugDisposition);
        if !p.treated_wrong_dx && !p.prior_success {
            self.streak_hit(i, false);
        }
    }

    pub(super) fn reject_unsupported_order(&mut self, i: usize, order: &str, kind: ClinicalFeedbackKind) {
        self.stats.completeness_score -= UNSUPPORTED_ORDER_POINTS;
        let charged =
            self.doctor
                .unsupported_order(&mut self.coins, self.now, &self.patients[i], order);
        self.corrective(i, kind, format!(
            "本病例无需{order}：基础分 -{UNSUPPORTED_ORDER_POINTS}，金币 -{charged}，压力 +{}",
            doctor::UNSUPPORTED_ORDER_STRESS
        ));
        self.refresh_score();
        self.check_stress();
    }

}
