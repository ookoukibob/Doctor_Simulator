use super::*;

fn game() -> Game {
    let mut g = Game {
        phase: "game".into(),
        now: 480,
        end: 1020,
        level: 1,
        next_arrival: 2000,
        ..Game::default()
    };
    g.patients.push(Patient {
        case: 0,
        name: "患者甲".into(),
        slot: "op-01".into(),
        status: "active".into(),
        complexity: -24,
        severity: 1,
        face: "F2".into(),
        spawn: 480,
        ..Patient::default()
    });
    g
}

fn act(g: &mut Game, kind: &str, choices: &[&str]) {
    g.clinical(0, kind, choices.iter().map(|s| s.to_string()).collect())
        .unwrap();
}

#[test]
fn queued_exams_do_not_move_the_clock_and_return_at_individual_due_times() {
    let mut g = game();
    let start = g.now;
    act(&mut g, "exam", &["psych_mood", "tsh"]);
    assert_eq!(g.now, start);
    assert!(g.patients[0].exams.is_empty());
    assert!(!g.notices.iter().any(|m| m.contains("检查结果已回")));

    let mut g = Game::load(&serde_json::to_string(&g).unwrap()).unwrap();
    act(&mut g, "exam", &["psych_mood"]);
    g.advance(5, false);
    assert_eq!(g.patients[0].exams.len(), 1);
    assert_eq!(g.patients[0].exams[0]["id"], "psych_mood");
    // 尚有未完成检查时，不提前发送回报通知。
    assert!(!g.notices.iter().any(|m| m.contains("检查结果已回")));
    g.advance(15, true);
    assert_eq!(g.patients[0].exams.len(), 2);
    assert_eq!(g.patients[0].exams[1]["id"], "tsh");
    g.advance(5, false);
    assert_eq!(
        g.notices
            .iter()
            .filter(|m| m.contains("检查结果已回"))
            .count(),
        1
    );
    assert!(g.notices.iter().any(|m| m.contains("检查结果已回")
        && m.contains("情绪与情感评估")
        && m.contains("甲状腺")));
}

#[test]
fn examining_patient_frees_room_and_checkout_waits_for_return_without_new_arrivals() {
    let mut g = game();
    g.now = g.end - 5;
    g.next_arrival = g.end;
    act(&mut g, "exam", &["tsh"]);
    assert_eq!(g.patients[0].status, "examining");
    assert!(g.patients[0].slot.is_empty());
    assert_eq!(g.free_slot(false, false).as_deref(), Some("op-01"));
    assert!(g.apply(&json!({"kind":"physical","i":0})).is_err());

    g.advance(5, false);
    assert_eq!((g.now, g.phase.as_str()), (g.end, "game"));
    assert_eq!(g.patients.len(), 1);
    let mut g = Game::load(&serde_json::to_string(&g).unwrap()).unwrap();
    g.apply(&json!({"kind":"standby","minutes":15})).unwrap();
    assert_eq!(g.patients[0].status, "active");
    assert_eq!(g.patients[0].exams.len(), 1);
    assert!(g.patients[0].slot.starts_with("op-"));
    assert_eq!(g.patients.len(), 1);
    g.advance(5, false);
    assert_eq!(g.phase, "game");
    act(&mut g, "discharge", &[]);
    assert_eq!(g.phase, "handoff");
}

#[test]
fn exam_return_takes_an_available_room_when_original_room_was_reused() {
    let mut g = game();
    act(&mut g, "exam", &["tsh"]);
    g.spawn(3);
    assert_eq!(g.patients[1].slot, "op-01");
    g.advance(20, false);
    assert_eq!(g.patients[0].status, "active");
    assert_eq!(g.patients[0].slot, "op-02");
    assert_eq!(g.patients[1].slot, "op-01");
}

#[test]
fn examination_score_requires_any_authored_exam_and_charges_only_excess_workup() {
    for (ids, check_score, penalty) in [
        (vec![], 0, 0),
        (vec!["crp", "hba1c"], 0, 0),
        (vec!["ecg"], 20, 0),
        (vec!["ecg", "tsh", "cbc"], 20, 0),
        (vec!["ecg", "crp", "hba1c"], 20, 0),
        (vec!["phq9", "panss", "ymrs", "ybocs", "mmse_moca"], 0, 0),
        (vec!["gad7", "phq9", "panss", "crp", "hba1c"], 20, 0),
        (vec!["gad7", "phq9", "crp", "hba1c", "psg"], 20, 2),
        (vec!["phq9", "crp", "hba1c", "tdm_lithium_valproate"], 0, 2),
        (vec!["ecg", "crp", "hba1c", "bun", "bun"], 20, 2),
        (vec!["crp", "hba1c", "bun", "albumin"], 0, 4),
    ] {
        let mut g = game();
        act(&mut g, "exam", &ids);
        g.advance(60, true);
        let p = &g.patients[0];
        let result = completeness(p);
        assert_eq!(result["breakdown"][2]["score"], check_score);
        assert_eq!(result["penaltyTotal"], penalty);
        if p.exams.iter().any(|e| e["id"] == "crp") {
            assert!(p
                .exams
                .iter()
                .any(|e| e["id"] == "crp" && e["result"] != "未见异常"));
        }
    }
}

#[test]
fn physical_and_interview_do_not_change_discharge_scoring_or_money() {
    let mut seed = game();
    act(&mut seed, "diagnosis", &["anxiety"]);
    act(&mut seed, "drug", &["sertraline", "lorazepam"]);
    act(&mut seed, "device", &["bp_monitor"]);
    seed.coins = 100;
    let mut baseline = seed.clone();
    act(&mut baseline, "discharge", &[]);
    assert_eq!(baseline.patients[0].report["totalScore"], 78);
    for (physical, interviewed) in [(true, false), (false, true), (true, true)] {
        let mut g = seed.clone();
        g.patients[0].physical = physical;
        g.patients[0].interviewed = interviewed;
        act(&mut g, "discharge", &[]);
        assert_eq!(g.patients[0].report, baseline.patients[0].report);
        assert_eq!(g.coins, baseline.coins);
        assert_eq!(
            g.stats.completeness_score,
            baseline.stats.completeness_score
        );
        assert_eq!(
            serde_json::to_value(&g.doctor).unwrap(),
            serde_json::to_value(&baseline.doctor).unwrap()
        );
    }
    act(&mut seed, "exam", &["ecg"]);
    seed.advance(60, true);
    act(&mut seed, "discharge", &[]);
    assert_eq!(seed.patients[0].report["totalScore"], 100);
    assert_eq!(
        seed.patients[0].report["breakdown"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
}

#[test]
fn ward_workup_deduction_is_capped_and_not_charged_again_on_return() {
    assert_eq!(workup_penalty(12), 10);
    let mut g = game();
    g.patients[0].slot = "wd-01".into();
    act(&mut g, "exam", &["crp", "hba1c", "bun"]);
    g.advance(60, true);
    act(&mut g, "discharge", &[]);
    assert_eq!(g.patients[0].report["penaltyTotal"], 2);
    let first_score = g.stats.completeness_score;
    assert_eq!(first_score, -72);
    g.patients[0].status = "active".into();
    g.patients[0].slot = "wd-01".into();
    act(&mut g, "discharge", &[]);
    assert_eq!(g.stats.completeness_score, first_score);
    assert_eq!(g.stats.finished, 1);
}

#[test]
fn clinical_corrected_diagnosis_and_combination() {
    let mut g = game();
    act(&mut g, "diagnosis", &["hyperthyroid"]);
    act(&mut g, "consult", &["endocrinology"]);
    assert_eq!((g.stats.consults, g.stats.wrong_treatments), (0, 1));
    act(&mut g, "diagnosis", &["anxiety"]);
    assert_eq!((g.stats.correct_diagnoses, g.stats.wrong_diagnoses), (1, 0));
    assert_eq!(g.collection, vec![0]);
    act(&mut g, "drug", &["sertraline", "lorazepam"]);
    assert_eq!(g.stats.correct_treatments, 0);
    assert_eq!(completeness(&g.patients[0])["totalScore"], 47);
    act(&mut g, "device", &["bp_monitor"]);
    assert_eq!(g.stats.correct_treatments, 1);
    assert!(g.clinical(0, "device", vec![]).is_err());
    assert_eq!(g.now, 525);
}

#[test]
fn clinical_wrong_then_retry() {
    let mut g = game();
    act(&mut g, "diagnosis", &["anxiety"]);
    act(&mut g, "device", &["bp_monitor"]);
    act(&mut g, "drug", &["donepezil"]);
    assert_eq!(g.stats.wrong_treatments, 1);
    assert_eq!(g.patients[0].complexity, -28);
    act(&mut g, "drug", &["sertraline", "lorazepam"]);
    assert_eq!(g.stats.correct_treatments, 0);
    act(&mut g, "device", &["bp_monitor"]);
    assert_eq!(g.stats.correct_treatments, 1);
    assert_eq!(g.patients[0].outcome, "improved");
}

#[test]
fn clinical_short_exam_returns_at_shift_end_and_the_long_exam_continues() {
    let mut g = game();
    g.now = g.end - 5;
    act(&mut g, "exam", &["psych_mood", "ecg"]);
    g.advance(5, false);
    assert_eq!(g.phase, "game");
    assert!(g.exam_overtime);
    assert_eq!(g.patients[0].exams.len(), 1);
    assert_eq!(
        g.patients[0].exams[0]["result"],
        workup_results(g.patients[0].data())["psych_mood"]
    );
}

#[test]
fn clinical_discharge_replaces_prior_grade() {
    let mut g = game();
    act(&mut g, "discharge", &[]);
    assert_eq!(
        (g.stats.completeness_rating, g.stats.completeness_score),
        (-14, -70)
    );
    let p = &mut g.patients[0];
    p.status = "active".into();
    p.slot = "op-01".into();
    p.monitor = V::Null;
    act(&mut g, "physical", &[]);
    act(&mut g, "exam", &["ecg", "tsh", "glu", "cbc", "cmp"]);
    g.advance(30, true);
    act(&mut g, "diagnosis", &["anxiety"]);
    act(&mut g, "drug", &["sertraline", "lorazepam"]);
    act(&mut g, "device", &["bp_monitor"]);
    act(&mut g, "discharge", &[]);
    let p = &g.patients[0];
    assert_eq!(p.report["totalScore"], 100);
    assert_eq!(p.report["receipt"]["baseDelta"], 110);
    assert_eq!(
        (g.stats.completeness_rating, g.stats.completeness_score),
        (8, 40)
    );
    assert_eq!(p.monitor["shouldDeteriorate"], false);
}

#[test]
fn clinical_monitor_rolls_once() {
    let mut g = game();
    act(&mut g, "discharge", &[]);
    assert_eq!(g.patients[0].monitor["returnProbability"], 0.55);
    g.patients[0].monitor["returnRoll"] = json!(0.54);
    assert!(!g.monitor_triggered(0, 2));
    assert!(g.monitor_triggered(0, 3));
    assert_eq!(g.patients[0].monitor["currentComplexity"], -40);
    assert!(!g.monitor_triggered(0, 5));
}

#[test]
fn clinical_every_case_can_be_treated_through_the_action_api() {
    for difficulty in ["easy", "normal"] {
        for (case, c) in cases().iter().enumerate() {
            let mut g = game();
            g.difficulty = difficulty.into();
            g.patients.clear();
            g.spawn(case);
            g.apply(&json!({"kind":"diagnosis","i":0,"choices":[c["correctDiagnosisId"]]}))
                .unwrap();
            if regimens::requires_review(c) {
                g.apply(&json!({"kind":"interview","i":0})).unwrap();
                g.apply(&json!({"kind":"physical","i":0})).unwrap();
            }
            let drugs = if c["id"] == "ext_psychiatry_9694f079" {
                if !g.patients[0].physical {
                    g.apply(&json!({"kind":"physical","i":0})).unwrap();
                }
                json!(["quetiapine"])
            } else {
                c["correctDrugIds"].clone()
            };
            let has_drugs = drugs.as_array().is_some_and(|orders| !orders.is_empty());
            if has_drugs {
                g.apply(&json!({"kind":"drug","i":0,"choices":drugs}))
                    .unwrap();
            }
            if !ids(c, "correctDeviceIds").is_empty() {
                g.apply(&json!({"kind":"device","i":0,"choices":c["correctDeviceIds"]}))
                    .unwrap();
            }
            if c["wardPlan"].is_object() {
                assert!(g.patients[0].ward_monitor_ready());
                assert_eq!(g.patients[0].outcome, "partial");
                assert_eq!(g.stats.correct_treatments, 0);
                continue; // The entire staged path is covered by the ward-specific test.
            }
            if !has_drugs && g.patients[0].outcome != "improved" {
                let route = c["carePlan"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|row| row["correct"] == true)
                    .unwrap();
                if !g.patients[0].interviewed {
                    g.apply(&json!({"kind":"interview","i":0,"choices":[]}))
                        .unwrap();
                }
                g.apply(&json!({"kind":"care","i":0,"choices":[route["id"]]}))
                    .unwrap();
                g.advance(10, true);
            }
            let p = &g.patients[0];
            assert_eq!(p.correct, Some(true), "{}", c["id"]);
            assert_eq!(p.outcome, "improved", "{}", c["id"]);
            assert!(!p.critical || p.stabilized);
            assert_eq!(g.stats.correct_treatments, 1);
        }
    }
}

#[test]
fn surgery_history_retains_completed_and_handoff_operations() {
    let mut g = game();
    act(&mut g, "admit", &[]);
    act(&mut g, "surgery", &["burr_hole_drainage"]);
    g.advance(40, false);
    act(&mut g, "surgery", &["burr_hole_drainage"]);
    let history_before_handoff = g.patients[0].surgery_history.len();
    let remaining = g.patients[0].surgery_until - g.now;
    assert!(remaining > 0);
    g.finish(true);
    assert_eq!(g.patients[0].surgery_history.len(), history_before_handoff);
    assert_eq!(g.patients[0].surgery_until, remaining);
    assert_eq!(g.patients[0].surgery_id, "burr_hole_drainage");
    g.continue_shift();
    assert_eq!(g.patients[0].surgery_until, g.now + remaining);
    g.advance(remaining, false);
    let history = &g.patients[0].surgery_history;
    assert_eq!(history.len(), 2);
    assert_eq!(history[0]["completedAt"], "09:00");
    assert_eq!(history[0]["earlyAtHandoff"], false);
    assert_eq!(history[0]["kind"], "unindicated");
    assert_eq!(history[1]["earlyAtHandoff"], false);
    assert!(history[1]["summary"].as_str().unwrap().contains("-60"));
}

#[test]
fn clinical_ward_surgery_settles_only_once() {
    let mut g = game();
    g.patients[0].complexity = -35;
    g.patients[0].severity = 2;
    act(&mut g, "admit", &[]);
    assert!(g.clinical(0, "admit", vec![]).is_err());
    act(&mut g, "surgery", &["burr_hole_drainage"]);
    assert_eq!(g.patients[0].surgery_until, 540);
    g.now = 540; // exercise settlement at the operation deadline
    g.settle_surgery(0);
    g.settle_surgery(0);
    assert_eq!(g.stats.wrong_surgeries, 1);
    assert_eq!(g.patients[0].complexity, -51);
    act(&mut g, "discharge", &[]);
    assert_eq!(g.stats.unstable_discharges, 1);
    assert_eq!(g.stats.finished, 1);
}

#[test]
fn improved_patient_discharges_without_penalty_in_ward_and_outpatient() {
    // 1. 病房中原本 F4 且 needs_admission 的患者好转后出院：不扣不稳定出院分、不触发恶化监测。
    let mut g = game();
    g.patients[0].slot = "wd-01".into();
    g.patients[0].face = "F4".into();
    g.patients[0].needs_admission = true;
    act(&mut g, "diagnosis", &["anxiety"]);
    act(&mut g, "drug", &["sertraline"]);
    act(&mut g, "device", &["bp_monitor"]);
    assert_eq!(g.patients[0].outcome, "improved");
    assert!(g.patients[0].stabilized);
    assert_eq!(g.patients[0].face, "F1");
    act(&mut g, "discharge", &[]);
    assert_eq!(g.stats.unstable_discharges, 0);
    // 仅诊断 + 治疗 = 70 分（70–79 档 -20），不附加 -30 不稳定出院惩罚。
    assert_eq!(g.patients[0].report["receipt"]["baseDelta"], -20);
    assert_eq!(g.patients[0].monitor["shouldDeteriorate"], false);

    // 2. 门诊中 needs_admission 且 critical 的患者好转后直接离院：不扣未收治入院/危重离院惩罚。
    let mut g = game();
    g.patients[0].slot = "op-01".into();
    g.patients[0].face = "F6".into();
    g.patients[0].needs_admission = true;
    g.patients[0].critical = true;
    g.patients[0].countdown = 70; // A live normal critical period, not an expired one.
    act(&mut g, "physical", &[]);
    act(&mut g, "exam", &["ecg"]);
    g.advance(30, true);
    act(&mut g, "diagnosis", &["anxiety"]);
    act(&mut g, "drug", &["sertraline"]);
    act(&mut g, "device", &["bp_monitor"]);
    g.patients[0].slot = "op-01".into();
    act(&mut g, "discharge", &[]);
    assert_eq!(g.patients[0].report["penaltyTotal"], 0);
    assert_eq!(g.patients[0].report["totalScore"], 100);
    assert_eq!(g.patients[0].monitor["shouldDeteriorate"], false);
}

#[test]
fn exam_return_keeps_the_original_area_regardless_of_admission_need() {
    for (origin, critical, needs_admission) in [
        ("op-01", false, true),
        ("op-01", true, false),
        ("wd-01", false, true),
    ] {
        let mut g = game();
        let p = &mut g.patients[0];
        p.slot = origin.into();
        p.admitted = origin.starts_with("wd-");
        p.needs_admission = needs_admission;
        p.critical = critical;
        p.countdown = if critical { 60 } else { 0 };
        act(&mut g, "exam", &["psych_mood"]);
        g.advance(10, true);
        let p = &g.patients[0];
        assert_eq!(p.status, "active");
        assert_eq!(p.slot, origin);
        assert_eq!(p.admitted, origin.starts_with("wd-"));
        assert_eq!(p.countdown, if critical { 50 } else { 0 }); // includes four minutes in testing
        assert!(g.notice_log.iter().any(|n| n.kind == "lab"
            && n.at == 484
            && n.slot == p.slot
            && n.text.contains("返回续诊")));
    }
}

#[test]
fn exam_return_waits_for_a_slot_in_the_original_area() {
    let mut g = game();
    g.patients[0].needs_admission = true;
    act(&mut g, "exam", &["psych_mood"]);
    for _ in 0..9 {
        g.spawn(0);
    }
    g.advance(10, true);
    assert_eq!(g.patients[0].status, "waiting");
    assert!(g.patients[0].exam_returning);
    assert!(g.patients[0].slot.is_empty());
    let mut at_close = g.clone();
    at_close.now = at_close.end - 5;
    at_close.advance(10, true);
    assert!(at_close.exam_overtime && at_close.patients[0].exam_followthrough);
    assert_eq!(at_close.patients[0].status, "waiting");
    g.patients[1].status = "left".into();
    g.assign_waiting();
    assert_eq!(g.patients[0].slot, "op-01");
    assert!(!g.patients[0].admitted);
    act(&mut g, "admit", &[]);
    assert_eq!(g.patients[0].slot, "wd-01");
    assert!(g.patients[0].admitted);
}
