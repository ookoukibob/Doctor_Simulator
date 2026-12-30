use super::*;

const SHOCK: &str = "card_stemi_shock_01";

fn case_index(id: &str) -> usize {
    all_cases().iter().position(|c| c["id"] == id).unwrap()
}

fn spawn(index: usize, difficulty: &str) -> Game {
    let mut g = Game {
        phase: "game".into(),
        department: all_cases()[index]["department"].as_str().unwrap().into(),
        difficulty: difficulty.into(),
        level: 1,
        critical_enabled: true,
        now: 480,
        end: 1020,
        ..Game::default()
    };
    g.spawn(index);
    g
}

fn command(g: &mut Game, kind: &str) -> Result<(), String> {
    let c = g.patients[0].data();
    let choices = match kind {
        "diagnosis" => json!([c["correctDiagnosisId"]]),
        "drug" => c["correctDrugIds"].clone(),
        "device" => c["correctDeviceIds"].clone(),
        _ => json!([]),
    };
    g.apply(&json!({"i":0, "kind":kind, "choices":choices}))
}

#[test]
fn new_reviewed_drug_and_device_spawns_have_a_difficulty_rounded_floor() {
    for (difficulty, ordinary, reviewed) in [
        ("easy", 90, 90),
        ("normal", 70, 70),
        ("hard", 55, 55),
        ("hell", 40, 55),
    ] {
        for (i, c) in all_cases()
            .iter()
            .enumerate()
            .filter(|(_, c)| c["critical"] == true)
        {
            let g = spawn(i, difficulty);
            let p = &g.patients[0];
            let in_group = c["department"] == "cardiology"
                && c["requiresMedicationReview"] == true
                && c["correctDrugIds"]
                    .as_array()
                    .is_some_and(|a| !a.is_empty())
                && c["correctDeviceIds"]
                    .as_array()
                    .is_some_and(|a| !a.is_empty());
            let expected = if !p.critical {
                0
            } else if in_group {
                reviewed
            } else {
                ordinary
            };
            assert_eq!(p.countdown, expected, "{difficulty} {}", c["id"]);
            assert!(!p.critical_rescue_extension_used);
        }
    }
}

#[test]
fn both_order_sequences_from_each_authored_fresh_hell_case_succeed_once() {
    let mut tested = 0;
    for (i, c) in all_cases().iter().enumerate().filter(|(_, c)| {
        c["department"] == "cardiology"
            && regimens::requires_review(c)
            && !ids(c, "correctDrugIds").is_empty()
            && !ids(c, "correctDeviceIds").is_empty()
            && !c["wardPlan"].is_object()
    }) {
        for sequence in [
            ["diagnosis", "physical", "interview", "drug", "device"],
            ["diagnosis", "device", "physical", "interview", "drug"],
        ] {
            let mut g = spawn(i, "hell");
            let p = &g.patients[0];
            assert!(p.diagnosis.is_empty() && !p.physical && !p.interviewed);
            for (step, kind) in sequence.iter().enumerate() {
                command(&mut g, kind).unwrap();
                assert_eq!(
                    g.patients[0].status, "active",
                    "{} {sequence:?} after {kind}",
                    c["id"]
                );
                let finished = step == sequence.len() - 1;
                assert_eq!(g.stats.correct_treatments, i32::from(finished));
                assert_eq!(g.patients[0].settled_score, if finished { 45 } else { 0 });
            }
            assert_eq!(g.patients[0].outcome, "improved");
            assert!(command(&mut g, sequence[4]).is_err());
            assert_eq!(g.stats.correct_treatments, 1);
            tested += 1;
        }
    }
    assert_eq!(tested, 34);
}

#[test]
fn authentic_mid_visit_conversion_opens_window_only_after_threshold() {
    let mut g = spawn(case_index("card_ppcm_02"), "hell");
    assert!(!g.patients[0].critical);
    g.patients[0].critical_rescue_extension_used = true; // previously spent, not a new episode yet
    g.patients[0].critical_rescue_extension_minutes = 25;
    let now = g.now;
    // Native progression is 28; Hell consumes two units per actual minute.
    g.advance_patients_to(now + 13, None);
    assert!(!g.patients[0].critical);
    assert!(g.patients[0].critical_rescue_extension_used);
    g.advance_patients_to(now + 14, None);
    assert!(g.patients[0].critical);
    assert_eq!(g.patients[0].countdown, 55);
    assert!(!g.patients[0].critical_rescue_extension_used);
    assert_eq!(g.patients[0].critical_rescue_extension_minutes, 0);
    g.advance_patients_to(now + 20, None);
    assert_eq!(g.patients[0].countdown, 49);
}

#[test]
fn urgent_return_and_scheduled_followup_start_fresh_windows() {
    for urgent in [true, false] {
        let mut g = spawn(case_index(SHOCK), "hell");
        command(&mut g, "diagnosis").unwrap();
        command(&mut g, "device").unwrap();
        command(&mut g, "physical").unwrap();
        command(&mut g, "discharge").unwrap();
        assert!(g.patients[0].critical_rescue_extension_used);
        let at = g.now + 5;
        // Use the actual discharge/monitor record; fix only its random scheduling decisions.
        let p = &mut g.patients[0];
        assert_eq!(p.status, "discharged");
        p.monitor["returnRoll"] = json!(if urgent { 0.0 } else { 1.0 });
        p.followup = at;
        g.process_events(at, false, false, false);
        let i = usize::from(!urgent);
        assert_eq!(g.stats.returns, i32::from(urgent));
        assert_eq!(g.patients.len(), 1 + i);
        let returned = &g.patients[i];
        assert!(returned.critical);
        assert_eq!(
            (returned.status.as_str(), returned.spawn, returned.countdown),
            ("active", at, 55)
        );
        assert_eq!(returned.physical, urgent);
        assert!(!returned.critical_rescue_extension_used);
        assert_eq!(returned.critical_rescue_extension_minutes, 0);
        if urgent {
            // Same patient record, but the fresh monitored crisis may earn its own extension.
            command(&mut g, "device").unwrap();
            assert_eq!(g.patients[0].countdown, 50); // 55 + 10 - 15
            assert!(g.patients[0].critical_rescue_extension_used);
        } else {
            assert!(g.patients[0].critical_rescue_extension_used); // the old visit is untouched
            assert_eq!(g.patients[0].critical_rescue_extension_minutes, 10);
        }
    }
}

#[test]
fn old_live_window_survives_reloads_reads_incorrect_corrections_and_pending_orders() {
    let mut g = spawn(case_index(SHOCK), "hell");
    g.patients[0].countdown = 40; // legacy period already in progress
    for _ in 0..2 {
        let save = serde_json::to_string(&g).unwrap();
        g = Game::load(&save).unwrap();
        g.apply(&json!({"kind":"view"})).unwrap();
        assert_eq!(g.patients[0].countdown, 40);
    }
    g.apply(&json!({"i":0,"kind":"diagnosis","choices":["aortic_dissection"]}))
        .unwrap();
    assert_eq!(g.patients[0].countdown, 30);
    command(&mut g, "diagnosis").unwrap();
    assert_eq!(g.patients[0].countdown, 20);
    assert!(command(&mut g, "drug").is_err());
    assert_eq!(g.patients[0].countdown, 20);
    command(&mut g, "device").unwrap();
    assert!(g.patients[0].devices_confirmed);
    assert_eq!(g.patients[0].countdown, 15); // 20 + 10 rescue minutes - 15 for this order
    assert!(g.patients[0].critical_rescue_extension_used);
    command(&mut g, "device").unwrap();
    assert_eq!(g.patients[0].status, "deceased");
    assert_eq!(
        g.notice_log.iter()
            .filter(|n| n.patient == Some(0) && n.text.contains("抢救时间 +10"))
            .count(),
        1
    );
    let mut g = Game::load(&serde_json::to_string(&g).unwrap()).unwrap();
    assert!(command(&mut g, "device").is_err());
    g.advance_patients_to(g.now + 10, None);
    assert_eq!((g.patients[0].countdown, g.stats.deaths), (0, 1));
}

#[test]
fn already_expired_critical_save_cannot_receive_a_new_window_on_deterioration() {
    let mut g = spawn(case_index(SHOCK), "hell");
    g.patients[0].countdown = 0;
    g.patients[0].deterioration = 1.;
    let mut g = Game::load(&serde_json::to_string(&g).unwrap()).unwrap();
    assert_eq!(g.patients[0].countdown, 0);
    g.advance_patients_to(g.now + 1, None);
    assert_eq!(
        (g.patients[0].status.as_str(), g.patients[0].countdown),
        ("deceased", 0)
    );
}

#[test]
fn failed_surgery_cannot_lengthen_a_live_window() {
    let mut g = spawn(case_index(SHOCK), "hell");
    let p = &mut g.patients[0];
    p.surgery_until = g.now;
    p.surgery_id = "unindicated".into();
    p.countdown = 4;
    g.settle_surgery(0);
    assert!(g.patients[0].countdown <= 4);
    assert_eq!(g.stats.wrong_surgeries, 1);
}

#[test]
fn wrong_final_order_cannot_restart_an_expired_legacy_window() {
    let mut g = spawn(case_index(SHOCK), "normal");
    for kind in ["diagnosis", "physical", "interview", "device"] {
        command(&mut g, kind).unwrap();
    }
    let wrong = g.options(&g.patients[0])["drug"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| {
            !ids(g.patients[0].data(), "correctDrugIds")
                .contains(&o["id"].as_str().unwrap().to_owned())
        })
        .unwrap()["id"]
        .clone();
    g.patients[0].countdown = 0;
    g.apply(&json!({"i":0,"kind":"drug","choices":[wrong]}))
        .unwrap();
    assert_eq!(g.stats.wrong_treatments, 0);
    assert_eq!(
        (g.patients[0].status.as_str(), g.patients[0].countdown),
        ("deceased", 0)
    );
}

#[test]
fn floor_is_structural_not_a_cardiology_id_or_department_list() {
    let g = spawn(case_index(SHOCK), "hell");
    // Older explicit review and a non-primary medication route still qualify.
    let candidate = json!({"id":"future_template","department":"neurology","medicationReview":"review",
                         "effectiveDrugIds":["test_rx"],"correctDeviceIds":["monitor"]});
    assert_eq!(g.critical_windows().for_case(&candidate), 55);
    for (key, value) in [
        ("requiresMedicationReview", json!(false)),
        ("wardPlan", json!({})),
        ("effectiveDrugIds", json!([])),
        ("correctDeviceIds", json!([])),
    ] {
        let mut excluded = candidate.clone();
        excluded[key] = value;
        assert_eq!(g.critical_windows().for_case(&excluded), 40, "{key}");
    }
}

#[test]
fn expired_saved_period_cannot_collect_final_order_reward_at_current_time() {
    let mut g = spawn(case_index(SHOCK), "hell");
    for kind in ["diagnosis", "physical", "interview", "device"] {
        command(&mut g, kind).unwrap();
    }
    assert!(g.patients[0].devices_confirmed);
    assert!(!g.patients[0].stabilized);
    g.patients[0].countdown = 0;
    let now = g.now;
    let coins = g.coins;
    let mut restored = Game::load(&serde_json::to_string(&g).unwrap()).unwrap();
    assert_eq!(restored.patients[0].status, "deceased");
    assert!(command(&mut restored, "drug").is_err());
    assert_eq!(restored.now, now);
    assert_eq!(restored.coins, coins);
    assert_eq!(restored.stats.correct_treatments, 0);
    assert_eq!(restored.stats.deaths, 1);
    let again = Game::load(&serde_json::to_string(&restored).unwrap()).unwrap();
    assert_eq!(again.stats.deaths, 1);
}

#[test]
fn restored_stabilized_zero_countdown_is_not_an_expired_period() {
    let mut g = spawn(case_index(SHOCK), "hell");
    let p = &mut g.patients[0];
    p.stabilized = true;
    p.countdown = 0;
    let restored = Game::load(&serde_json::to_string(&g).unwrap()).unwrap();
    assert_eq!(restored.patients[0].status, "active");
    assert!(restored.patients[0].stabilized);
    assert_eq!(restored.patients[0].countdown, 0);
    assert_eq!(restored.stats.deaths, 0);
}

#[test]
fn only_fresh_critical_episode_resets_extension_after_wrong_surgery() {
    for (stable, prior, remaining, used) in [
        (true, 0, 40, false), // reviewed Hell base 55 minus the existing surgical penalty
        (true, 4, 4, true), // stabilization alone is not proof the old clock stopped
        (false, 40, 25, true),
        (false, 4, 4, true),
        (false, 0, 0, true),
    ] {
        let mut g = spawn(case_index(SHOCK), "hell");
        command(&mut g, "diagnosis").unwrap();
        command(&mut g, "device").unwrap();
        if stable {
            command(&mut g, "interview").unwrap();
            command(&mut g, "drug").unwrap();
        }
        assert_eq!(g.patients[0].stabilized, stable);
        assert!(g.patients[0].critical_rescue_extension_used);
        g.apply(&json!({"i": 0, "kind": "surgery", "choices": ["rf_ablation"]}))
            .unwrap();
        // Include pending operations at a very short or already expired saved boundary.
        g.patients[0].countdown = prior;
        let due = g.patients[0].surgery_until;
        g.process_events(due, false, false, false);
        let p = &g.patients[0];
        assert_eq!(g.stats.wrong_surgeries, 1);
        assert!(!p.stabilized);
        assert_eq!(
            (p.countdown, p.critical_rescue_extension_used),
            (remaining, used),
            "stable={stable} prior={prior}"
        );
        assert_eq!(p.critical_rescue_extension_minutes, if used {10} else {0});
    }
}

#[test]
fn monitored_return_without_a_free_critical_slot_does_not_refresh_extension() {
    let mut g = spawn(case_index("psy_nms_01"), "normal");
    command(&mut g, "diagnosis").unwrap();
    command(&mut g, "drug").unwrap();
    command(&mut g, "discharge").unwrap();
    assert!(g.patients[0].critical_rescue_extension_used);
    g.patients[0].monitor["returnRoll"] = json!(0.0);
    g.spawn(case_index("psy_delirium_01")); // occupies the only normal psychiatry critical slot
    let at = g.now + 5;
    g.process_events(at, false, false, false);
    let p = &g.patients[0];
    assert_eq!((g.stats.returns, p.status.as_str()), (1, "active"));
    assert!(!p.critical && p.countdown == 0 && p.critical_rescue_extension_used);
    assert!(g.patients[1].critical && !g.patients[1].critical_rescue_extension_used);
}

fn carry_critical_surgery(at: i32, countdown: i32, extra: bool, next_gate: bool) -> Game {
    let index = case_index("psy_delirium_01");
    let mut g = spawn(index, "hard");
    g.mode = "endless".into();
    g.next_arrival = 0;
    if extra {
        g.now = 990;
        g.apply(&json!({"kind":"surgery","i":0,"choices":["burr_hole_drainage"]})).unwrap();
        g.spawn(index);
    }
    let i = usize::from(extra);
    g.now = at;
    assert!(g.critical_enabled && g.patients[i].critical);
    g.patients[i].countdown = countdown;
    g.apply(&json!({"kind":"surgery","i":i,"choices":["burr_hole_drainage"]})).unwrap();
    assert_eq!((g.phase.as_str(), g.now), ("handoff", 1020));
    g.apply(&json!({"kind":"next"})).unwrap();
    assert_eq!((g.level, g.now), (2, 1020));
    assert!(g.patients[..=i].iter().all(|p| p.critical && p.surgery_until > g.now));
    // Keep the real carried charts; isolate either possible roll from random walk-ins.
    g.patients.truncate(i + 1);
    g.critical_enabled = next_gate;
    g.next_arrival = 0;
    g
}

fn reloaded(g: &Game) -> Game {
    Game::load(&serde_json::to_string(g).unwrap()).unwrap()
}

#[test]
fn critical_handoff_preparation_deadline_cannot_be_evaded_by_reloading() {
    for gate in [false, true] {
        let live = carry_critical_surgery(1015, 12, false, gate);
        for mut g in [live.clone(), reloaded(&live)] {
            let p = &g.patients[0];
            assert_eq!((p.critical, p.countdown, p.surgery_preparing), (true, 7, true));
            g.apply(&json!({"kind":"standby_until_event"})).unwrap();
            assert_eq!((g.now, g.patients[0].status.as_str(), g.stats.deaths), (1027, "deceased", 1));
            assert_eq!((g.patients[0].surgery_until, g.stats.successful_surgeries), (0, 0));
            assert_eq!(reloaded(&g).stats.deaths, 1);
        }
    }
}

#[test]
fn critical_handoff_operation_pauses_then_resumes_the_same_clock_across_reload() {
    for gate in [false, true] {
        let live = carry_critical_surgery(1005, 55, false, gate);
        let due = live.patients[0].surgery_until;
        for mut g in [live.clone(), reloaded(&live)] {
            let p = &g.patients[0];
            assert_eq!((p.critical, p.countdown, p.surgery_preparing), (true, 40, false));
            g.advance_to(due - 1, doctor::Activity::Standby, false);
            assert_eq!(g.patients[0].countdown, 40);
            let mut g = reloaded(&g);
            g.advance_to(due, doctor::Activity::Standby, false);
            assert_eq!(g.stats.wrong_surgeries, 1);
            let mut g = reloaded(&g);
            assert_eq!((g.patients[0].critical, g.patients[0].countdown), (true, 25));
            g.advance_to(due + 25, doctor::Activity::Standby, false);
            assert_eq!((g.patients[0].status.as_str(), g.stats.deaths), ("deceased", 1));
        }
    }
}

#[test]
fn critical_handoff_multiple_patients_reserve_slots_before_new_crises() {
    let index = case_index("psy_delirium_01");
    for gate in [false, true] {
        for carried in [1, 2] {
            let mut g = carry_critical_surgery(1015, 55, carried == 2, gate);
            g.spawn(index);
            assert_eq!(g.patients[carried].critical, gate && carried == 1);
            // A spurious additional critical from the save cannot displace either
            // true handoff, even when reordered to the front of the patient list.
            g.spawn(index);
            let mut invalid = g.patients.pop().unwrap();
            invalid.critical = true;
            invalid.countdown = 55;
            invalid.carried = true; // treatment-credit flag is not surgical provenance
            g.patients.insert(0, invalid);
            let mut restored = reloaded(&g);
            assert!(restored.patients[1..=carried].iter().all(|p| p.critical));
            assert_eq!(restored.occupied_critical_slots(), if gate { 2 } else { carried });
            if !gate { assert!(!restored.patients[0].critical); }
            restored.spawn(index);
            assert!(!restored.patients.last().unwrap().critical);
        }
    }
}

#[test]
fn critical_handoff_rejects_stale_unrelated_or_excess_provenance() {
    let g = carry_critical_surgery(1015, 55, false, false);
    let mut save = serde_json::to_value(&g).unwrap();
    let real = save["patients"][0].clone();
    let mut stale = real.clone();
    stale["critical_handoff"]["from_level"] = json!(0);
    let mut unrelated = real.clone();
    unrelated["surgery_id"] = json!("");
    unrelated["surgery_until"] = json!(0);
    unrelated["surgery_history"] = json!([]);
    let mut wrong_operation = real.clone();
    wrong_operation["critical_handoff"]["surgery_id"] = json!("not_an_operation");
    save["patients"] = json!([stale, unrelated, wrong_operation, real, real, real]);
    // Only provenance differs in this fixture. Each active visit needs its own bed.
    for (index, patient) in save["patients"].as_array_mut().unwrap().iter_mut().enumerate() {
        patient["slot"] = format!("wd-{:02}", index + 1).into();
    }
    let restored = Game::load(&save.to_string()).unwrap();
    assert_eq!(restored.patients.iter().map(|p| p.critical).collect::<Vec<_>>(),
               [false, false, false, true, true, false]);
}
