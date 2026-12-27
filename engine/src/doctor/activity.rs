//! Doctor capacity, work/rest adjustments, and income/time projections.
use super::*;

impl Doctor {
    pub(crate) fn exhausted(&self) -> bool {
        self.stress >= 100
    }
    pub(crate) fn time_tenths(&self) -> i32 {
        12 - (self.energy.clamp(0, 100) / 20).min(4)
    }
    pub(super) fn income_tenths(&self) -> i32 {
        match self.morale {
            ..=19 => 8,
            20..=39 => 9,
            40..=79 => 10,
            _ => 12,
        }
    }
    pub(crate) fn effects(&self) -> V {
        let mask = match self.focus {
            ..=19 => 45,
            20..=39 => 30,
            40..=59 => 15,
            _ => 0,
        };
        json!({"mask":mask,"timeTenths":self.time_tenths(),"incomeTenths":self.income_tenths()})
    }
    pub(crate) fn adjust(&mut self, stress: i32, energy: i32, focus: i32, morale: i32) {
        self.stress = self.stress.saturating_add(stress).clamp(0, 100);
        self.energy = self.energy.saturating_add(energy).clamp(0, 100);
        self.focus = self.focus.saturating_add(focus).clamp(0, 100);
        self.morale = self.morale.saturating_add(morale).clamp(0, 100);
    }

    pub(crate) fn elapse(&mut self, minutes: i32, activity: Activity) {
        let units = minutes.max(0) / 5;
        match activity {
            Activity::Work => self.adjust(units, -units, -units, 0),
            Activity::Standby => {
                let rest = units.max(1);
                // 降低待命恢复速率（每 5 分钟减压 1、回精 1、回专 1、回士气 1），增强跨班续航压力。
                self.adjust(-rest, rest, rest, (rest + 1) / 2);
            }
            // 诊断按次结算，不能再叠加这 5 分钟的普通工作消耗。
            Activity::Reconfirm => {}
            Activity::Diagnosis { correct: true } => self.adjust(-2, 0, 2, 2),
            Activity::Diagnosis { correct: false } => {
                let mut rng = rand::thread_rng();
                let stress = rng.gen_range(3..=5);
                let mut cost = || rng.gen_range(1..=3);
                self.adjust(stress, -cost(), -cost(), -cost());
            }
        }
    }

    pub(crate) fn night_fatigue(&mut self, minutes: i32) {
        let extra = minutes.max(0) / 10;
        if extra > 0 {
            self.adjust(extra, -extra, 0, 0);
        }
    }
}
