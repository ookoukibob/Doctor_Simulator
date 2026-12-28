//! Discharge settlement, action receipt and post-discharge monitoring.
//! The timeline owns actual elapsed time and return scheduling.
use super::*;

impl Game {
    pub(super) fn discharge(&mut self, i: usize, direct: bool) {
        let before = self.rating;
        self.refresh_score();
        let raw = self.raw_rating();
        let score = self.score;
        let easy = self.easy();
        let p = &mut self.patients[i];
        let op = p.slot.starts_with("op-");
        // A mild-looking face does not cancel documented instability after relapse.
        let unstable = !p.treatment_complete()
            && (unstable_face(p) || op || (p.first_treatment_credit.is_some() && p.unstable));
        let previous_score = number(&p.report["scoreDelta"]);
        let previous_rating = number(&p.report["ratingDelta"]);
        let previous_ward_exam_penalty = number(&p.report["wardExamPenalty"]);
        // 门诊与病房统一结算完整性报告；返院后替换上次奖惩，避免重复得分。
        let first_finish = p.report["patientId"].is_null();
        self.stats.completeness_score += previous_ward_exam_penalty;
        p.report = assessment(p, op);
        let correct_label = p.data()["diagnosisOptions"].as_array().and_then(|options| {
            options
                .iter()
                .find(|option| option["id"] == p.data()["correctDiagnosisId"])
                .and_then(|option| option["label"].as_str())
        });
        p.report["diagnosisReview"] = json!({
            "selected": (!p.diagnosis.is_empty()).then(|| {
                diagnosis(p).and_then(|option| option["label"].as_str()).unwrap_or(&p.diagnosis)
            }),
            "correct": correct_label,
            "isCorrect": p.correct
        });
        p.report["patientId"] = json!(i);
        p.report["repeatFinish"] = json!(!first_finish);
        // Pending modules form one in-progress submission; never combine one
        // with a different, previously settled order in the discharge snapshot.
        let pending = p.drugs_confirmed || p.devices_confirmed;
        p.report["finalDrugs"] = json!(if pending { &p.drugs } else { &p.settled_drugs });
        p.report["finalDevices"] = json!(if pending { &p.devices } else { &p.settled_devices });
        let adjustment = number(&p.report["ratingDelta"]) - previous_rating;
        let mut base_delta = number(&p.report["scoreDelta"]) - previous_score;
        self.stats.completeness_rating += adjustment;
        self.stats.completeness_score += base_delta;
        if first_finish {
            self.stats.finished += 1;
        }
        if !op && unstable {
            self.stats.unstable_discharges += 1;
            base_delta -= 30;
        }
        let discharge_settlement = if first_finish {
            let total_score = number(&p.report["totalScore"]);
            let misdiagnosed = p.correct == Some(false);
            let treated_effective = p.treatment_complete();
            let breakdown_wrong = i32::from(!treated_effective)
                + i32::from(p.correct.is_none())
                + i32::from(
                    p.report["breakdown"]
                        .as_array()
                        .and_then(|arr| arr.iter().find(|item| item["key"] == "exams"))
                        .is_some_and(|item| number(&item["score"]) == 0),
                );
            let penalty_wrong = p.report["penalties"].as_array().map_or(0, Vec::len) as i32;
            Some((
                p.name.clone(),
                total_score,
                breakdown_wrong + penalty_wrong,
                misdiagnosed,
                treated_effective,
            ))
        } else {
            None
        };
        let summary = format!(
            "{} {} · 完整性 {} 分（{}）",
            p.name,
            if op { "结束诊断" } else { "已出院" },
            p.report["totalScore"],
            p.report["grade"].as_str().unwrap()
        );
        p.monitor = create_monitor(p, self.now, easy, op);
        let naiwa_success = p.correct == Some(true) && !unstable && p.monitor["shouldDeteriorate"] == false;
        p.status = "discharged".into();
        p.pending_exams.clear();
        p.slot.clear();
        p.followup_done = false;
        p.followup = 0;
        let start = if self.level % 2 == 0 { 1020 } else { 480 };
        let earliest = ((start + self.end) / 2).max(self.now + 5);
        let latest = self.end - 30;
        let mut rng = rand::thread_rng();
        if !self.overtime
            && !self.exam_overtime
            && earliest < latest
            && rng.gen_bool(if unstable { 0.15 } else { 0.05 })
        {
            p.followup = rng.gen_range(earliest..latest);
        }
        let mut raw_delta = self.raw_rating() - raw;
        self.refresh_rating();
        let initial_net = self.rating - before;
        let initial_score_net = self.score - score;
        if let Some((name, total_score, wrong_items, misdiagnosed, treated_effective)) =
            discharge_settlement
        {
            self.doctor.settle_discharge(
                &mut self.coins,
                self.now,
                &name,
                total_score,
                wrong_items,
                misdiagnosed,
                treated_effective,
            );
            self.check_stress();
        }
        // Keep the historical notice order (departure, then admission/return).
        // Only a direct discharge includes the same-instant queue reconciliation;
        // the discharge inside expedited admission has its own patient-local receipt.
        let original = format!("{summary} · 当班净变化 {initial_net:+} · 总分 {initial_score_net:+}");
        if naiwa_success { self.naiwa_cue("hola", i); }
        self.emit("followup", Some(i), original.clone());
        let notice_id = self.next_notice_id;
        if direct {
            let raw_without_clamp = self.raw_rating() - self.rating_clamp_offset;
            if self.assign_available_waiters() {
                self.refresh_rating();
            }
            self.finish_empty_overtime();
            // Preserve both original rating refreshes and their clamp offsets:
            // the receipt's raw delta should include actual changes in the state,
            // not the accumulated clipping from either refresh.
            raw_delta += self.raw_rating() - self.rating_clamp_offset - raw_without_clamp;
        }
        let net = self.rating - before;
        let score_net = self.score - score;
        self.patients[i].report["receipt"] = json!({
            "ratingBefore":before,"rawBefore":raw,"scoreBefore":score,"previousRating":previous_rating,
            "previousScore":previous_score,"ratingAfter":self.rating,"ratingNet":net,"scoreAfter":self.score,
            "scoreNet":score_net,"loadDelta":raw_delta-adjustment,"adjustment":net-raw_delta,
            "baseDelta":base_delta,"multiplier":(self.multiplier()*10000.).round()/10000.,
            "monitoring":self.patients[i].monitor["shouldDeteriorate"],"windowMinutes":5
        });
        if (net, score_net) != (initial_net, initial_score_net) {
            let settled = format!("{summary} · 当班净变化 {net:+} · 总分 {score_net:+}");
            if let Some(notice) = self.notice_log.iter_mut().find(|n| n.id == notice_id) {
                notice.text = settled.clone();
            }
            let original = format!("{} · {original}", self.patients[i].name);
            if let Some(notice) = self.notices.iter_mut().rev().find(|n| **n == original) {
                *notice = format!("{} · {settled}", self.patients[i].name);
            }
        }
    }
}

fn create_monitor(p: &Patient, now: i32, easy: bool, op: bool) -> V {
    let resolved = p.treatment_complete() || (p.surgery_done && p.stabilized);
    let critical = p.critical && !p.stabilized;
    let worsened = p.outcome == "worsened" || p.wrong_surgeries > 0;
    let unmet = p.needs_admission && op && !resolved && !p.stabilized;
    let potential = p.data()["canBecomeCritical"] == true && !p.prevented;
    let mut risk: f64 = 0.;
    if critical {
        risk += 3.5;
    }
    if worsened {
        risk += 2.8;
    }
    if !resolved {
        risk += 2.2;
    }
    risk += match p.correct {
        None => 1.,
        Some(false) => 1.4,
        Some(true) => 0.,
    };
    if unmet {
        risk += 1.6;
    }
    if potential && !p.stabilized {
        risk += 1.;
    }
    if (unstable_face(p) || p.severity >= 3) && !resolved && !p.stabilized {
        risk += 1.;
    }
    let safe = resolved && !critical && !unmet && !worsened;
    let rate = if safe {
        0.
    } else {
        (risk * if easy { 75. } else { 100. }).round() / 100.
    };
    let chance = if rate == 0. {
        0.
    } else if critical || worsened {
        0.6
    } else if unmet || (!resolved && p.correct != Some(true)) {
        0.55
    } else if !resolved {
        0.45
    } else {
        0.3
    };
    json!({
        "active":true,"source":if op {"finish_diagnosis"}else{"discharge"},
        "dischargedAt":now,"windowMinutes":5,"elapsedMinutes":0,
        "baselineComplexity":p.complexity,"baselineSeverityTier":p.severity,"baselineCritical":p.critical,
        "currentComplexity":p.complexity,"currentSeverityTier":p.severity,"currentCritical":p.critical,
        "canBecomeCritical":potential,"stabilizedAtDischarge":p.stabilized,
        "shouldDeteriorate":rate>0.,"deteriorationRatePerMin":rate,"returnProbability":chance,
        "returnRolled":false,"returnRoll":null,"deterioratedWithoutReturn":false,
        "triggered":false,"triggerReason":null
    })
}

impl Game {
    pub(crate) fn monitor_triggered(&mut self, i: usize, delta: i32) -> bool {
        let m = &mut self.patients[i].monitor;
        if m["active"] != true || m["triggered"] == true || delta <= 0 {
            return false;
        }
        let elapsed = number(&m["elapsedMinutes"]);
        let window = number(&m["windowMinutes"]);
        let step = delta.min((window - elapsed).max(0));
        m["elapsedMinutes"] = json!(elapsed + step);
        if elapsed + step >= window {
            m["active"] = false.into();
        }
        if m["shouldDeteriorate"] != true || step == 0 {
            return false;
        }
        let drop = m["deteriorationRatePerMin"].as_f64().unwrap_or(0.) * step as f64;
        let accumulated =
            ((m["accumulatedDrop"].as_f64().unwrap_or(0.) + drop) * 100.).round() / 100.;
        m["accumulatedDrop"] = json!(accumulated);
        // 与 JS Math.round 一致，负半数向正无穷取整。
        let complexity =
            ((number(&m["currentComplexity"]) as f64 - drop + 0.5).floor() as i32).max(-100);
        let mut severity = number(&m["currentSeverityTier"]).max(tier(complexity));
        if m["canBecomeCritical"] == true && complexity <= -85 {
            severity = 5;
            m["currentCritical"] = true.into();
        }
        m["currentComplexity"] = json!(complexity);
        m["currentSeverityTier"] = json!(severity);
        let loss = (number(&m["baselineComplexity"]) - complexity).max(accumulated.round() as i32);
        let critical = if m["baselineCritical"] == true {
            m["stabilizedAtDischarge"] != true && loss >= 5
        } else {
            m["currentCritical"] == true
        };
        let reason = if critical {
            "危重病情迅速恶化"
        } else if loss >= 10 {
            "离院后短时间内病情急剧下滑"
        } else if severity > number(&m["baselineSeverityTier"]) && loss >= 6 {
            "离院后病情分级加重"
        } else if complexity <= -70 && loss >= 4 {
            "离院后病情跌破警戒线"
        } else {
            return false;
        };
        // 即使本次未返院也结束监测，避免短时操作增加抽取机会。
        let chance = m["returnProbability"]
            .as_f64()
            .unwrap_or(0.6)
            .clamp(0., 0.6);
        let roll = m["returnRoll"]
            .as_f64()
            .unwrap_or_else(|| rand::thread_rng().gen());
        m["returnRoll"] = json!(roll);
        m["returnRolled"] = true.into();
        m["active"] = false.into();
        if roll < chance {
            m["triggered"] = true.into();
            m["triggerReason"] = reason.into();
            true
        } else {
            m["deterioratedWithoutReturn"] = true.into();
            false
        }
    }
}
