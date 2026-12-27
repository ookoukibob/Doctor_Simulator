//! Arrival scheduling, weighted case selection and critical slot capacity.
//! Preserve the RNG draw order, template history, day/night rules and pressure
//! checkpoints. Placement and patient episode initialization are delegated.
use super::*;

fn random_name(male: bool) -> String {
    let mut rng = rand::thread_rng();
    let surnames = "王李张刘陈杨黄赵周吴徐孙马朱胡郭何林高罗郑梁谢宋唐许韩冯邓曹彭曾肖田董袁潘于蒋蔡余杜叶程魏苏吕丁任卢";
    let given = if male {
        "伟 强 磊 军 勇 明 超 辉 建 文 华 平 宇 浩 凯 俊 杰 涛 鹏 飞 鑫 祥 瑞 博 泽 晨 阳 航 宁 志强 建国 海峰 永强 大伟 文博"
    } else {
        "芳 娜 敏 静 丽 艳 娟 霞 秀英 桂英 婷 雪 倩 琳 欣 颖 洁 璐 梓涵 雨萌 悦 雅 彤 琪 妍 佳 慧 晓丽 玉梅 爱玲 淑珍 文静"
    };
    let surname = surnames
        .chars()
        .nth(rng.gen_range(0..surnames.chars().count()))
        .unwrap();
    let names: Vec<_> = given.split_whitespace().collect();
    format!("{}{}", surname, names.choose(&mut rng).unwrap())
}

fn arrival_weight(case: &V, night: bool, easy: bool) -> f64 {
    let complexity = case["initialComplexity"].as_i64().unwrap_or(0);
    if case["critical"] == true {
        if night {
            8.
        } else {
            6.
        }
    } else if !easy && case["canBecomeCritical"] == true {
        if night {
            5.
        } else {
            4.
        }
    } else if complexity <= -60 || case["needsAdmission"] == true {
        if night {
            4.
        } else {
            3.
        }
    } else {
        1.
    }
}

pub(super) fn arrival_totals(rows: impl Iterator<Item = &'static V>, night: bool) -> (f64, f64) {
    rows.fold((0., 0.), |(critical, other), c| {
        let weight = arrival_weight(c, night, false);
        if c["critical"] == true {
            (critical + weight, other)
        } else {
            (critical, other + weight)
        }
    })
}

pub(super) fn normal_critical_scale(candidates: &[usize], night: bool) -> f64 {
    let (base_critical, base_other) = arrival_totals(
        cases().iter().filter(|c| c["expansionCategory"].is_null()),
        night,
    );
    let (critical, other) = arrival_totals(candidates.iter().map(|&i| &all_cases()[i]), night);
    if critical == 0. || base_other == 0. || other == 0. {
        return 1.;
    }
    // Keep adding urgent scenarios from increasing the chance of an immediate
    // critical arrival in Normal. Do not boost a pool below the legacy ratio.
    (base_critical * other / (base_other * critical)).clamp(f64::MIN_POSITIVE, 1.)
}

impl Game {
    pub(super) fn schedule_arrival(&mut self) {
        let delay = rand::thread_rng().gen_range(40.0_f64..70.0).round() as i32;
        let due = self.now + delay;
        self.next_arrival = if !self.night() && (720..810).contains(&due) {
            810
        } else {
            due
        };
    }

    pub(super) fn occupied_critical_slots(&self) -> usize {
        self.patients
            .iter()
            .filter(|p| p.occupies_critical_slot())
            .count()
    }

    pub(super) fn remaining_critical_slots(&self) -> Option<usize> {
        self.critical_capacity()
            .map(|cap| cap.saturating_sub(self.occupied_critical_slots()))
    }

    pub(super) fn critical_slot_free(&self) -> bool {
        self.remaining_critical_slots() != Some(0)
    }

    pub(super) fn pressure_shift(&self) -> bool {
        self.department != "psychiatry"
            && (self.difficulty == "hell" || (self.mode == "campaign" && self.level == 8))
    }

    pub(super) fn critical_arrival(&mut self) {
        let pool: Vec<_> = all_cases()
            .iter()
            .enumerate()
            .filter(|(_, c)| c["department"] == self.department && c["critical"] == true)
            .map(|(i, _)| i)
            .collect();
        let fresh: Vec<_> = pool
            .iter()
            .copied()
            .filter(|i| !self.patients.iter().any(|p| p.case == *i))
            .collect();
        let candidates = if fresh.is_empty() { &pool } else { &fresh };
        if let Some(&index) = candidates.choose(&mut rand::thread_rng()) {
            self.spawn(index);
        }
    }

    pub(super) fn arrival(&mut self) {
        let allow_critical = self.critical_slot_free();
        let mut pool: Vec<_> = all_cases()
            .iter()
            .enumerate()
            .filter(|(_, c)| {
                c["department"] == self.department && (allow_critical || c["critical"] != true)
            })
            .map(|(i, _)| i)
            .collect();
        // A small specialty may exhaust its templates before handoff. Cycle
        // through the least-used ones; spawn assigns a distinct variant ID.
        let seen = |index: usize| self.patients.iter().filter(|p| p.case == index).count();
        let minimum = if self.department == "psychiatry" {
            0
        } else {
            pool.iter().map(|&i| seen(i)).min().unwrap_or(0)
        };
        pool.retain(|&i| seen(i) == minimum);
        if self.department != "psychiatry" {
            if let Some(&index) = pool.choose(&mut rand::thread_rng()) {
                self.spawn(index);
            }
            return;
        }
        // 跨班优先避开近期已出现过的病例模板，防止连续两班抽到高度重复的病例。
        let fresh: Vec<_> = pool
            .iter()
            .copied()
            .filter(|i| !self.recent_cases.contains(i))
            .collect();
        let candidates = if fresh.is_empty() { &pool } else { &fresh };
        let night = self.night();
        let easy = self.easy();
        let mut rng = rand::thread_rng();
        let critical_scale = if self.difficulty == "normal" && allow_critical {
            normal_critical_scale(candidates, night)
        } else {
            1.
        };
        let picked = candidates
            .choose_weighted(&mut rng, |&i| {
                let c = &all_cases()[i];
                let weight = arrival_weight(c, night, easy);
                if c["critical"] == true {
                    weight * critical_scale
                } else {
                    weight
                }
            })
            .ok()
            .copied()
            .or_else(|| candidates.choose(&mut rng).copied());
        if let Some(index) = picked {
            self.spawn(index);
        }
    }

    pub(crate) fn spawn(&mut self, index: usize) {
        let c = &all_cases()[index];
        let complexity = c["initialComplexity"].as_i64().unwrap() as i32;
        let interval = c["deteriorationInterval"].as_f64().unwrap_or(50.);
        let critical = c["critical"] == true && self.critical_slot_free();
        let needs_admission = c["needsAdmission"] == true;
        let lo = c["ageRange"][0].as_i64().unwrap() as i32;
        let hi = c["ageRange"][1].as_i64().unwrap() as i32;
        // 通知按姓名关联患者，避免同一班内两名患者重名。
        let mut name = c["fixedName"]
            .as_str()
            .filter(|name| !name.trim().is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| random_name(c["sex"] == "male"));
        if self.patients.iter().any(|p| p.name == name) {
            name.push_str(&format!("（{}）", self.patients.len() + 1));
        }
        let mut p = Patient {
            case: index,
            variant: self.patients.iter().filter(|p| p.case == index).count() as i32,
            name,
            // 病历首句明确写出年龄时，避免随机档案与病历冲突。
            age: c["medicalRecord"]
                .as_str()
                .and_then(|s| s.trim_start_matches("患者").split_once('岁'))
                .and_then(|(age, _)| age.trim().parse().ok())
                .unwrap_or_else(|| rand::thread_rng().gen_range(lo..=hi)),
            visit: self.now,
            spawn: self.now,
            complexity,
            severity: tier(complexity),
            needs_admission,
            face: c["initialFace"].as_str().unwrap_or("F0").into(),
            deterioration: interval,
            progression: if c["canBecomeCritical"] == true {
                (interval * 0.8).max(20.)
            } else {
                0.
            },
            ..Patient::default()
        };
        if critical { p.begin_critical_episode(self.critical_windows().for_case(c)); }
        let classic = self.department != "psychiatry";
        let ward = classic && (self.night() || critical || needs_admission);
        self.place(p, ward, classic && self.night());
    }

}
