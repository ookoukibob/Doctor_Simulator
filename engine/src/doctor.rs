use super::*;

pub(super) const UNSUPPORTED_ORDER_STRESS: i32 = 10;
const UNSUPPORTED_ORDER_FINE: i32 = 12;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Entry {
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
    entries: Vec<Entry>,
}

impl Default for Doctor {
    fn default() -> Self {
        Self {
            stress: 10,
            energy: 100,
            focus: 90,
            morale: 75,
            net: 0,
            reward_tenths: 0,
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
