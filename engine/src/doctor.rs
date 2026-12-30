use super::*;

pub(super) const UNSUPPORTED_ORDER_STRESS: i32 = 10;
const UNSUPPORTED_ORDER_FINE: i32 = 12;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Entry {
    #[serde(default, skip_serializing_if = "is_zero")]
    pending_offset: i32,
    at: i32,
    patient: String,
    reason: String,
    requested: i32,
    delta: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Doctor {
    stress: i32,
    energy: i32,
    focus: i32,
    morale: i32,
    net: i32,
    reward_tenths: i32,
    // Whole theoretical balance minus the independently spendable balance.
    // The original chronological fractional carry remains in reward_tenths.
    #[serde(skip_serializing_if = "is_zero")]
    pub(super) pending_diagnosis: i32,
    // Independent ordinary income excludes diagnosis fractions until vest.
    // None means one common carry is sufficient (no unsettled diagnosis).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) ordinary_reward_tenths: Option<i32>,
    // A mandatory fine can exhaust the whole theoretical wallet before
    // its residue catches up with ordinary rounding. Never lend that coin.
    #[serde(skip_serializing_if = "is_zero")]
    pub(super) ordinary_rounding_shortfall: i32,
    entries: Vec<Entry>,
}

fn is_zero(amount: &i32) -> bool { *amount == 0 }

impl Default for Doctor {
    fn default() -> Self {
        Self {
            stress: 10,
            energy: 100,
            focus: 90,
            morale: 75,
            net: 0,
            reward_tenths: 0,
            pending_diagnosis: 0,
            ordinary_reward_tenths: None,
            ordinary_rounding_shortfall: 0,
            entries: vec![],
        }
    }
}

pub(super) enum Activity {
    Work,
    Standby,
    Diagnosis { correct: bool },
    Reconfirm,
}

mod activity;
mod ledger;
