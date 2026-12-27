//! Monetary ledger and existing clinical event settlements. Keep requested
//! amounts, clamping, morale fractions and event order in this one owner.
use super::*;

impl Doctor {
    pub(crate) fn clear_ledger(&mut self) {
        self.net = 0;
        self.reward_tenths = 0;
        self.entries.clear();
    }
    pub(crate) fn record_flat(
        &mut self,
        coins: &mut i32,
        at: i32,
        patient: &str,
        reason: String,
        requested: i32,
    ) {
        let balance = coins.saturating_add(requested).max(0);
        let delta = balance - *coins;
        *coins = balance;
        self.net += delta;
        self.entries.push(Entry {
            at,
            patient: patient.to_owned(),
            reason,
            requested,
            delta,
        });
    }

    pub(crate) fn record(
        &mut self,
        coins: &mut i32,
        at: i32,
        patient: &str,
        reason: String,
        base: i32,
    ) {
        // 小额奖励也享受士气倍率，未满一枚的部分在同一班内累计。罚金和技能价格始终按原值。
        let requested = if base > 0 {
            let tenths = base * self.income_tenths() + self.reward_tenths;
            self.reward_tenths = tenths % 10;
            tenths / 10
        } else {
            base
        };
        self.record_flat(coins, at, patient, reason, requested);
    }

    pub(crate) fn exam(&mut self, coins: &mut i32, at: i32, p: &Patient, name: &str) {
        self.record(coins, at, &p.name, format!("推荐检查 · {name}"), 6);
    }

    pub(crate) fn success(
        &mut self,
        coins: &mut i32,
        at: i32,
        p: &Patient,
        score: i32,
        extra: i32,
        matched_no_drug: bool,
    ) {
        if !p.prior_success {
            self.record(
                coins,
                at,
                &p.name,
                format!("治疗好转 · {score} 分"),
                if p.treated_wrong_dx { (score / 5).clamp(1, 20) } else { 20 },
            );
            if p.drugs.iter().any(|id| id != "no_drug") {
                // Preserve the existing payment, including the wrong-diagnosis
                // adjustment, but do not describe an extra drug as effective
                // when the scored plan was to withhold medication.
                let reason = if matched_no_drug { "有效处置" } else { "有效用药" };
                self.record(coins, at, &p.name, reason.into(), if p.treated_wrong_dx { 5 } else { 9 });
            } else if !p.treated_wrong_dx {
                self.record(coins, at, &p.name, "有效处置".into(), 9);
            }
        }
        self.excess(coins, at, p, extra);
        self.adjust(-6, 0, 3, 4);
    }

    pub(crate) fn excess(&mut self, coins: &mut i32, at: i32, p: &Patient, extra: i32) {
        if extra > 0 {
            self.record(
                coins,
                at,
                &p.name,
                format!("多余治疗 × {extra}"),
                -3 * extra,
            );
        }
    }

    pub(crate) fn worsening(
        &mut self,
        coins: &mut i32,
        at: i32,
        p: &Patient,
        wrong_drugs: usize,
        extra_devices: i32,
    ) {
        self.adjust(10, 0, -5, -6);
        if wrong_drugs > 0 {
            self.record(coins, at, &p.name, "错药致病情恶化".into(), -8);
        }
        // 已按恶化处罚第一种错药，避免同一药物再算一次多开。
        let extra = extra_devices + wrong_drugs.saturating_sub(1) as i32;
        self.excess(coins, at, p, extra);
    }

    pub(crate) fn unsupported_order(
        &mut self,
        coins: &mut i32,
        at: i32,
        p: &Patient,
        order: &str,
    ) -> i32 {
        self.adjust(UNSUPPORTED_ORDER_STRESS, 0, 0, 0);
        let before = *coins;
        self.record_flat(
            coins,
            at,
            &p.name,
            format!("无需{order}"),
            -UNSUPPORTED_ORDER_FINE,
        );
        before - *coins
    }

    pub(crate) fn surgery(&mut self, coins: &mut i32, at: i32, p: &Patient) {
        self.adjust(6, 0, -3, -4);
        self.record(coins, at, &p.name, "无指征手术".into(), -3);
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn settle_discharge(
        &mut self,
        coins: &mut i32,
        at: i32,
        patient: &str,
        score: i32,
        wrong_items: i32,
        misdiagnosed: bool,
        treated_effective: bool,
    ) {
        match score {
            90.. => {
                self.adjust(-4, 0, 2, 3);
                // 结诊固定奖励不叠加士气倍率，避免高士气下经济膨胀过快。
                self.record_flat(coins, at, patient, format!("结诊优秀 · {score} 分"), 15);
            }
            80..=89 => {
                self.adjust(0, 0, 1, 1);
                self.record_flat(coins, at, patient, format!("结诊良好 · {score} 分"), 8);
            }
            70..=79 => {
                self.adjust(6, 0, -2, -2);
            }
            50..=69 => {
                self.adjust(14, 0, -4, -5);
                if wrong_items > 0 {
                    self.record(
                        coins,
                        at,
                        patient,
                        format!("结诊偏低（{score} 分 · 缺漏/错误 {wrong_items} 项）"),
                        -8 * wrong_items,
                    );
                }
            }
            _ => {
                self.adjust(20, 0, -6, -8);
                if wrong_items > 0 {
                    self.record(
                        coins,
                        at,
                        patient,
                        format!("结诊严重偏低（{score} 分 · 缺漏/错误 {wrong_items} 项）"),
                        -12 * wrong_items,
                    );
                }
            }
        }
        if misdiagnosed {
            if treated_effective {
                self.adjust(6, 0, -2, -2);
                self.record(coins, at, patient, "误诊（治疗有效减免）".into(), -8);
            } else {
                self.adjust(18, 0, -6, -8);
                self.record(coins, at, patient, "误诊且治疗无效".into(), -25);
            }
        }
    }
}
