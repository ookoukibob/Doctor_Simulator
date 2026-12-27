//! Shift evaluation and score projection. Clamp offset, treatment coverage,
//! hint multiplier and all original score formulas live together.
use super::*;

impl Game {
    pub(crate) fn raw_rating(&self) -> i32 {
        let s = &self.stats;
        let baseline = 100
            - 6 * s.wrong_diagnoses
            - 5 * s.wrong_treatments
            - 18 * s.deaths
            - 10 * i32::from(s.unstable_prognosis > 0)
            + (4 * s.consults).min(12)
            + (5 * s.stabilized).min(15)
            + s.completeness_rating
            + self.rating_clamp_offset;
        let (count, total) = self
            .patients
            .iter()
            .filter(|p| p.status == "active")
            .fold((0, 0), |(n, sum), p| (n + 1, sum + p.complexity));
        if count == 0 {
            return baseline;
        }
        let cap = f64::from(self.outpatient_capacity() + 6);
        let occupancy = (count as f64 / cap).min(1.);
        // 按总容量累计负荷，避免“治好轻症患者出院反而拉低剩余患者均值导致当班扣分”的倒挂。
        let load = total as f64 / cap;
        // JS Math.round 遇到负半数时向正无穷取整。
        (baseline as f64 + load - (occupancy * 15.).floor() + 0.5).floor() as i32
    }

    pub(crate) fn multiplier(&self) -> f64 {
        let difficulty = f64::from(self.difficulty_percent()) / 100.;
        if self.used_hints {
            difficulty * 0.80
        } else {
            difficulty
        }
    }

    pub(crate) fn refresh_rating(&mut self) {
        let raw = self.raw_rating();
        let clamped = raw.clamp(-100, 100);
        if raw != clamped {
            // 丢弃超出 [-100, 100] 的溢出缓冲，使后续加减分立即生效。
            self.rating_clamp_offset += clamped - raw;
        }
        self.rating = clamped;
        self.refresh_score();
    }

    // 交班和离院前的收据以当前显示的当班评价计分，避免提前计入尚未刷新的负荷。
    pub(crate) fn refresh_score(&mut self) {
        let s = &self.stats;
        let raw = 1000
            + 50 * s.correct_diagnoses
            + 40 * s.correct_treatments
            + 30 * s.stabilized
            + 20 * s.consults
            - 80 * s.wrong_diagnoses
            - 60 * s.wrong_treatments
            - 200 * s.deaths
            - 30 * s.left
            - 30 * s.unstable_discharges
            - 30 * s.harmful
            - 10 * s.extras
            + s.completeness_score
            - 50 * s.returns
            + 50 * s.successful_surgeries
            - 60 * s.wrong_surgeries
            - 30 * s.redundant_surgeries
            + self.rating;
        self.score = (raw.max(0) as f64 * self.multiplier()).floor() as i32;
        // Keep survival-based unlocks and the raw score separate from stars.
        // Carried reviews cannot earn another initial treatment this shift.
        let patients = self.patients.iter().filter(|p| !p.carried).count() as i32;
        let treated = s.correct_treatments;
        let ceiling = if treated == 0 {
            0
        } else if treated * 4 < patients {
            1
        } else if treated * 2 < patients || s.deaths > 0 {
            2
        } else {
            3
        };
        self.stars = ceiling.min(match self.score {
            900.. => 3,
            700.. => 2,
            500.. => 1,
            400.. if self.easy() => 1,
            _ => 0,
        });
    }

}
