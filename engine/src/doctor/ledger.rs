//! Monetary ledger and existing clinical event settlements. Keep requested
//! amounts, clamping, morale fractions and event order in this one owner.
use super::*;
#[cfg(test)]
mod escrow_fraction_tests {
    use super::*;

    #[test]
    fn mandatory_fine_exhausts_held_whole_coins_without_creating_cash_or_losing_ordinary_carry() {
        let mut d = Doctor::default();
        let mut coins = 0;
        d.morale = 20;
        d.reward_tenths = 8;
        d.add_diagnosis_income(&mut coins, 0, "test", "diagnosis".into(), 15, false, true);
        d.record_flat(&mut coins, 1, "test", "fine".into(), -14);
        assert_eq!((coins, d.pending_diagnosis, d.reward_tenths), (0, 0, 3));
        d.record(&mut coins, 2, "test", "exam".into(), 6);
        // Original total is 5.7, independent ordinary-only total 6.2:
        // no sixth coin can be advanced until original chronology allows.
        assert_eq!((coins, d.pending_diagnosis, d.reward_tenths), (5, 0, 7));
        let mut early = d.clone();
        let mut early_coins = coins;
        early.settle_diagnosis(&mut early_coins, 3, false);
        assert_eq!((early_coins, early.reward_tenths), (5, 2));
        d.record(&mut coins, 4, "test", "exam".into(), 6);
        // Second ordinary payment restores the temporarily capped coin:
        // theoretical total 11.1 and independent total 11.6.
        assert_eq!((coins, d.pending_diagnosis, d.reward_tenths), (11, 0, 1));
        let mut early = d.clone();
        early.settle_diagnosis(&mut coins, 5, false);
        assert_eq!(early.reward_tenths, 6);
        d.settle_diagnosis(&mut coins, 6, true);
        assert_eq!((coins, d.reward_tenths), (11, 1));
    }

    #[test]
    fn fractional_only_hold_is_forgotten_on_abandon_and_retained_on_vest() {
        let mut d = Doctor::default();
        let mut coins = 0;
        d.morale = 20;
        d.reward_tenths = 0;
        d.add_diagnosis_income(&mut coins, 0, "test", "diagnosis".into(), 15, false, true);
        d.record_flat(&mut coins, 1, "test", "fine".into(), -13);
        assert_eq!((coins, d.pending_diagnosis, d.reward_tenths), (0, 0, 5));
        let mut early = d.clone();
        early.settle_diagnosis(&mut coins, 2, false);
        assert_eq!((coins, early.reward_tenths), (0, 0));
        d.settle_diagnosis(&mut coins, 3, true);
        assert_eq!((coins, d.reward_tenths), (0, 5));
    }
}


impl Doctor {
    pub(crate) fn clear_ledger(&mut self) {
        self.pending_diagnosis = 0;
        self.ordinary_reward_tenths = None;
        self.ordinary_rounding_shortfall = 0;
        self.net = 0;
        self.reward_tenths = 0;
        self.entries.clear();
    }

    fn post_entry(&mut self, coins: &mut i32, at: i32, patient: &str, reason: String,
        requested: i32, balance: i32, pending_offset: i32) {
        let delta = balance - *coins;
        *coins = balance;
        self.net += delta;
        self.entries.push(Entry {
            at,
            patient: patient.to_owned(),
            reason,
            requested,
            delta,
            pending_offset,
        });
    }

    fn record_split(&mut self, coins: &mut i32, at: i32, patient: &str,
        reason: String, theoretical_requested: i32, ordinary_requested: i32) {
        // Simulate the previous exact whole/fraction chronology in the
        // theoretical account, and the same ordinary events with independent
        // rounding in the spendable account. Both receive mandatory charges.
        // Skill purchases have already passed the spendable check.
        let total = (*coins + self.pending_diagnosis).saturating_add(theoretical_requested).max(0);
        let ordinary = coins.saturating_add(self.ordinary_rounding_shortfall)
            .saturating_add(ordinary_requested).max(0);
        let cash = ordinary.min(total);
        let held = total - cash;
        let pending_offset = if theoretical_requested < 0 {
            (self.pending_diagnosis - held).max(0)
        } else { 0 };
        let reason = if pending_offset > 0 { format!("{reason} · 暂存抵罚 {pending_offset}") } else { reason };
        self.pending_diagnosis = held;
        // The only cap mismatch is rounding (<1 coin) after original
        // mandatory charges consume all held whole coins; retain ordinary
        // eligibility for the next event without temporarily lending money.
        self.ordinary_rounding_shortfall = ordinary - cash;
        self.post_entry(coins, at, patient, reason, ordinary_requested, cash, pending_offset);
    }

    pub(crate) fn record_flat(
        &mut self,
        coins: &mut i32,
        at: i32,
        patient: &str,
        reason: String,
        requested: i32,
    ) {
        self.record_split(coins, at, patient, reason, requested, requested);
    }

    fn priced(base: i32, income_tenths: i32, carry: &mut i32) -> i32 {
        if base <= 0 { return base; }
        let tenths = base * income_tenths + *carry;
        *carry = tenths % 10;
        tenths / 10
    }

    pub(crate) fn add_diagnosis_income(&mut self, coins: &mut i32, at: i32, patient: &str,
        reason: String, amount: i32, flat: bool, hold: bool) {
        // Capture the ordinary carry before pricing the first held diagnosis.
        // Never add a diagnosis fraction to ordinary income, even indirectly.
        if hold && self.ordinary_reward_tenths.is_none() {
            self.ordinary_reward_tenths = Some(self.reward_tenths);
        }
        let income = self.income_tenths();
        let amount = if flat { amount } else { Self::priced(amount, income, &mut self.reward_tenths) };
        if !hold {
            self.record_flat(coins, at, patient, reason, amount);
            return;
        }
        let held = amount.min(i32::MAX - *coins - self.pending_diagnosis);
        self.pending_diagnosis += held;
        self.post_entry(coins, at, patient, format!("{reason} · 暂存 +{held}"), 0, *coins, 0);
    }

    pub(crate) fn settle_diagnosis(&mut self, coins: &mut i32, at: i32, grant: bool) {
        let held = std::mem::take(&mut self.pending_diagnosis);
        let ordinary = self.ordinary_reward_tenths.take();
        let shortfall = std::mem::take(&mut self.ordinary_rounding_shortfall);
        if held == 0 && ordinary.is_none() { return; }
        if grant {
            // Original chronological carry and total are exactly preserved.
            self.record_flat(coins, at, "医生", "诊断奖励 · 暂存结算".into(), held);
        } else {
            // Keep fractions earned by ordinary actions only. If mandatory
            // penalties capped an ordinary coin at the original whole total,
            // abandoning a shift cannot pay it from an unvested diagnosis.
            if let Some(carry) = ordinary { self.reward_tenths = carry; }
            let reason = format!("诊断奖励 · 未结算 {held}");
            self.post_entry(coins, at, "医生", reason, 0, *coins, 0);
        }
        debug_assert!((0..=1).contains(&shortfall));
    }

    pub(crate) fn record(
        &mut self,
        coins: &mut i32,
        at: i32,
        patient: &str,
        reason: String,
        base: i32,
    ) {
        // Price one event at its actual morale; both carries use that same
        // price, but only the theoretical carry includes diagnosis income.
        let income = self.income_tenths();
        let theoretical = Self::priced(base, income, &mut self.reward_tenths);
        let ordinary = self.ordinary_reward_tenths.as_mut()
            .map_or(theoretical, |carry| Self::priced(base, income, carry));
        self.record_split(coins, at, patient, reason, theoretical, ordinary);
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
        let before = *coins + self.pending_diagnosis;
        self.record_flat(
            coins,
            at,
            &p.name,
            format!("无需{order}"),
            -UNSUPPORTED_ORDER_FINE,
        );
        before - (*coins + self.pending_diagnosis)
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
