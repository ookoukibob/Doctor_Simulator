use super::*;

const NMS: &str = "psy_nms_01";
const DELIRIUM: &str = "psy_delirium_01";
const NOTICE: &str = "病情暂时稳定，抢救时间 +10 分钟（仍需完成治疗）";

fn index(id: &str) -> usize {
    all_cases().iter().position(|c| c["id"] == id).unwrap()
}

fn game(ids: &[&str], difficulty: &str) -> Game {
    let mut g = Game {
        phase: "game".into(),
        department: all_cases()[index(ids[0])]["department"]
            .as_str()
            .unwrap()
            .into(),
        mode: "endless".into(),
        level: 2,
        critical_enabled: true,
        difficulty: difficulty.into(),
        now: 1020,
        end: 1560,
        next_arrival: 2000,
        ..Game::default()
    };
    for id in ids {
        g.spawn(index(id));
    }
    g
}

fn submit(g: &mut Game, i: usize, kind: &str, choices: V) -> Result<(), String> {
    g.apply(&json!({"i":i, "kind":kind, "choices":choices}))
}

fn order(g: &mut Game, i: usize, kind: &str) -> Result<(), String> {
    let c = g.patients[i].data();
    let choices = match kind {
        "diagnosis" => json!([c["correctDiagnosisId"]]),
        "drug" => c["correctDrugIds"].clone(),
        "device" => c["correctDeviceIds"].clone(),
        _ => json!([]),
    };
    submit(g, i, kind, choices)
}

fn used(g: &Game, i: usize) -> bool {
    g.patients[i].critical_rescue_extension_used
}

fn extra_device(g: &Game) -> String {
    let required = ids(g.patients[0].data(), "correctDeviceIds");
    let options = g.options(&g.patients[0]);
    options["device"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|o| o["id"].as_str())
        .find(|id| !required.iter().any(|d| d == id))
        .unwrap()
        .to_owned()
}

fn notices(g: &Game, i: usize) -> usize {
    g.notice_log
        .iter()
        .filter(|n| n.patient == Some(i) && n.kind == "change" && n.text == NOTICE)
        .count()
}

#[test]
fn dual_critical_correct_orders_survive() {
    for cases in [[NMS, DELIRIUM], [DELIRIUM, NMS]] {
        for (first, last) in [("drug", "device"), ("device", "drug")] {
            let mut g = game(&cases, "hard");
            assert!(g
                .patients
                .iter()
                .all(|p| p.status == "active" && p.critical && p.countdown == 55));
            let start = g.now;
            for i in 0..2 {
                order(&mut g, i, "diagnosis").unwrap();
                let (before, other, at) =
                    (g.patients[i].countdown, g.patients[1 - i].countdown, g.now);
                order(&mut g, i, first).unwrap();
                let elapsed = g.now - at;
                assert_eq!(
                    g.patients[i].countdown,
                    before + 10 - elapsed,
                    "{cases:?} {first} {i}"
                );
                if i == 0 {
                    assert_eq!(g.patients[1].countdown, other - elapsed);
                    assert_eq!(notices(&g, 1), 0);
                }
                assert!(used(&g, i) && !g.patients[i].stabilized);
                order(&mut g, i, last).unwrap();
                let p = &g.patients[i];
                assert!(p.status == "active" && p.stabilized && p.countdown == 0);
                assert_eq!((p.settled_score, notices(&g, i)), (45, 1));
            }
            assert_eq!(
                (g.now - start, g.stats.correct_treatments, g.stats.deaths),
                (70, 2, 0)
            );
        }
    }
}

#[test]
fn partial_valid_module_grants_once_before_cost() {
    for (selection, score) in [
        (json!(["ns_iv", "bromocriptine"]), 45),
        (json!(["amantadine"]), 35),
    ] {
        let mut g = game(&[NMS], "hard");
        order(&mut g, 0, "diagnosis").unwrap();
        let coins = g.coins;
        for expected_gain in [10, 0] {
            let (before, at) = (g.patients[0].countdown, g.now);
            submit(&mut g, 0, "drug", selection.clone()).unwrap();
            let p = &g.patients[0];
            assert_eq!(p.countdown - before, expected_gain - (g.now - at));
            assert!(used(&g, 0) && !p.stabilized);
            assert_eq!(
                (
                    p.settled_score,
                    g.stats.correct_treatments,
                    g.coins,
                    notices(&g, 0)
                ),
                (0, 0, coins, 1)
            );
        }
        order(&mut g, 0, "device").unwrap();
        assert_eq!(
            (
                g.patients[0].settled_score,
                g.stats.correct_treatments,
                notices(&g, 0)
            ),
            (score, 1, 1)
        );
    }
}

#[test]
fn reviewed_device_first_grants_without_unlocking_drugs() {
    for difficulty in ["easy", "normal", "hard", "hell"] {
        let mut g = game(&["card_stemi_shock_01"], difficulty);
        order(&mut g, 0, "diagnosis").unwrap();
        let (before, at) = (g.patients[0].countdown, g.now);
        order(&mut g, 0, "device").unwrap();
        assert_eq!(
            g.patients[0].countdown,
            before + 10 - (g.now - at),
            "{difficulty}"
        );
        let at = g.now;
        assert!(order(&mut g, 0, "drug").unwrap_err().contains("知情人访谈"));
        assert_eq!(g.now, at);
        assert!(!g.patients[0].interviewed && used(&g, 0));
        order(&mut g, 0, "interview").unwrap();
        order(&mut g, 0, "drug").unwrap();
        assert_eq!((g.patients[0].settled_score, notices(&g, 0)), (45, 1));
    }
}

#[test]
fn device_cannot_qualify_an_unreviewed_pending_drug() {
    let mut g = game(&["card_stemi_shock_01"], "hard");
    order(&mut g, 0, "diagnosis").unwrap();
    // A partial drug in a restored record is not evidence that its review was done.
    g.patients[0].drugs = vec!["aspirin".into()];
    g.patients[0].drugs_confirmed = true;
    order(&mut g, 0, "device").unwrap();
    assert!(!used(&g, 0) && !g.patients[0].interviewed);
    assert_eq!((g.stats.wrong_treatments, notices(&g, 0)), (1, 0));
}

#[test]
fn valid_pending_subset_preserves_corrective_feedback_and_grants() {
    for (partial, choices, exact) in [
        ("drug", json!(["ns_iv"]), "device"),
        ("device", json!(["monitor_multi"]), "drug"),
    ] {
        let mut g = game(&[NMS], "hard");
        order(&mut g, 0, "diagnosis").unwrap();
        submit(&mut g, 0, partial, choices).unwrap();
        assert!(!used(&g, 0));
        let (before, at) = (g.patients[0].countdown, g.now);
        order(&mut g, 0, exact).unwrap();
        assert_eq!(g.patients[0].countdown, before + 10 - (g.now - at));
        assert_eq!(g.patients[0].outcome, "partial");
        assert!(g.patients[0]
            .clinical_feedback
            .as_ref()
            .unwrap()
            .text
            .contains("不完整"));
        assert_eq!((g.stats.wrong_treatments, notices(&g, 0)), (0, 1));
    }
}

#[test]
fn invalid_empty_and_incomplete_modules_never_grant() {
    let mut g = game(&[NMS], "hard");
    order(&mut g, 0, "device").unwrap(); // Not yet diagnosed.
    assert!(!used(&g, 0));
    submit(&mut g, 0, "diagnosis", json!(["heat_stroke"])).unwrap();
    order(&mut g, 0, "drug").unwrap(); // Allowed by ordinary prescription rules, not by rescue.
    assert!(!used(&g, 0));
    for (kind, choices) in [
        ("device", json!(["monitor_multi"])),
        ("drug", json!(["ns_iv"])), // part of a scored combination, never a whole plan alone
        ("drug", json!(["haloperidol"])),
        ("drug", json!(["ns_iv", "lorazepam", "sertraline"])), // complete regimen plus unrelated medication
        ("drug", json!([])),
        ("device", json!([])),
        ("unknown", json!([])),
    ] {
        let mut g = game(&[NMS], "hard");
        order(&mut g, 0, "diagnosis").unwrap();
        let invalid = choices.as_array().unwrap().is_empty();
        let result = submit(&mut g, 0, kind, choices);
        assert_eq!(result.is_err(), invalid, "{kind}: {result:?}");
        assert!(!used(&g, 0));
        assert_eq!(notices(&g, 0), 0);
    }
    let mut g = game(&[NMS], "hard");
    order(&mut g, 0, "diagnosis").unwrap();
    let mut all = ids(g.patients[0].data(), "correctDeviceIds");
    all.push(extra_device(&g));
    submit(&mut g, 0, "device", json!(all)).unwrap();
    assert!(!used(&g, 0));
    assert_eq!(notices(&g, 0), 0);
}

#[test]
fn incompatible_other_module_keeps_existing_wrong_order_penalty() {
    for (case, partial, choices, exact) in [
        (NMS, "drug", json!(["ns_iv", "haloperidol"]), "device"),
        (NMS, "drug", json!(["ns_iv", "sertraline"]), "device"),
        (NMS, "device", V::Null, "drug"),
        // Each drug belongs to a real plan, but no single plan contains both.
        (
            "card_ant_stemi_01",
            "drug",
            json!(["ticagrelor", "clopidogrel"]),
            "device",
        ),
    ] {
        let mut g = game(&[case], "hard");
        order(&mut g, 0, "diagnosis").unwrap();
        let choices = if partial == "device" {
            json!([extra_device(&g)])
        } else {
            choices
        };
        submit(&mut g, 0, partial, choices).unwrap();
        let (before, at) = (g.patients[0].countdown, g.now);
        order(&mut g, 0, exact).unwrap();
        assert_eq!(g.patients[0].countdown, before - 20 - (g.now - at));
        assert_eq!(g.patients[0].outcome, "worsened");
        assert!(!used(&g, 0));
        assert!(g.patients[0].clinical_feedback.is_some());
        assert_eq!((notices(&g, 0), g.stats.wrong_treatments), (0, 1));
    }
}

#[test]
fn sentinel_care_ward_noncritical_and_expired_do_not_grant() {
    for (case, kind) in [
        ("onc_rectal_01", "drug"),
        ("exp_psy_acute_hypona_rowing", "device"),
        ("psy_acute_toxic_delirium_huang", "device"),
    ] {
        let mut g = game(&[case], "hard");
        order(&mut g, 0, "diagnosis").unwrap();
        order(&mut g, 0, kind).unwrap();
        assert!(!used(&g, 0));
        assert_eq!(notices(&g, 0), 0);
    }
    let mut g = game(&[NMS], "easy"); // Psychiatry Easy natively disables critical spawns.
    assert!(!g.patients[0].critical);
    order(&mut g, 0, "diagnosis").unwrap();
    order(&mut g, 0, "drug").unwrap();
    assert!(!used(&g, 0));
    assert_eq!(notices(&g, 0), 0);

    let mut g = game(&[NMS], "hard");
    order(&mut g, 0, "diagnosis").unwrap();
    g.patients[0].countdown = 0; // Recovery at the exact deadline dispatches death, not the order.
    order(&mut g, 0, "drug").unwrap();
    assert_eq!(
        (
            g.patients[0].status.as_str(),
            g.stats.deaths,
            notices(&g, 0)
        ),
        ("deceased", 1, 0)
    );
    assert!(!used(&g, 0));
}

#[test]
fn full_treatment_does_not_grant_again() {
    // Bedside equipment is ordered while noncritical; this real case deteriorates
    // during the order's normal cost. The final prescription has no prior grant to mask a bug.
    let mut g = game(&["card_ppcm_02"], "hell");
    order(&mut g, 0, "diagnosis").unwrap();
    assert!(!g.patients[0].critical);
    order(&mut g, 0, "device").unwrap();
    assert!(g.patients[0].critical && g.patients[0].devices_confirmed);
    order(&mut g, 0, "interview").unwrap();
    let coins = g.coins;
    order(&mut g, 0, "drug").unwrap();
    let p = &g.patients[0];
    assert!(p.stabilized && p.countdown == 0);
    assert_eq!((p.settled_score, g.stats.correct_treatments), (45, 1));
    assert_eq!(g.coins - coins, 15 + 29); // vested diagnosis + unchanged treatment and medication rewards
    let coins = g.coins;
    assert!(order(&mut g, 0, "drug").is_err());
    assert_eq!(
        (g.coins, g.stats.correct_treatments, notices(&g, 0)),
        (coins, 1, 0)
    );
    assert!(!used(&g, 0));
}

#[test]
fn extension_survives_save_and_reorder() {
    let mut g = game(&[NMS, DELIRIUM], "hard");
    order(&mut g, 0, "diagnosis").unwrap();
    order(&mut g, 0, "drug").unwrap();
    let mut g = Game::load(&serde_json::to_string(&g).unwrap()).unwrap();
    assert_eq!(
        (g.now, g.patients[0].countdown, g.patients[1].countdown),
        (1040, 45, 35)
    );
    assert!(used(&g, 0) && !used(&g, 1));
    // An independent grant on the other patient must neither refresh nor consume this one.
    let mut other = g.clone();
    order(&mut other, 1, "diagnosis").unwrap();
    order(&mut other, 1, "drug").unwrap();
    assert_eq!(
        (other.patients[0].countdown, other.patients[1].countdown),
        (25, 25)
    );
    assert_eq!((notices(&other, 0), notices(&other, 1)), (1, 1));

    submit(&mut g, 0, "diagnosis", json!(["heat_stroke"])).unwrap();
    assert_eq!(g.patients[0].correct, Some(false));
    order(&mut g, 0, "diagnosis").unwrap();
    assert_eq!(g.patients[0].correct, Some(true));
    order(&mut g, 0, "drug").unwrap();
    assert_eq!(
        (g.now, g.patients[0].countdown, g.patients[1].countdown),
        (1070, 15, 5)
    );
    assert!(used(&g, 0) && !used(&g, 1));
    assert_eq!((notices(&g, 0), notices(&g, 1)), (1, 0));
}

#[test]
fn off_bed_service_and_handoff_preserve_the_same_rescue_episode() {
    for (case, service, choice, status) in [
        (NMS, "exam", "psych_mood", "examining"),
        (
            "exp_psy_acute_serotonin_clonus",
            "care",
            "choice_a",
            "referring",
        ),
    ] {
        let mut g = game(&[case], "normal");
        order(&mut g, 0, "diagnosis").unwrap();
        order(&mut g, 0, "drug").unwrap();
        let start = g.now;
        let bed = g.patients[0].slot.clone();
        let remaining = g.patients[0].countdown;
        assert_eq!(remaining, 70);
        g.end = start + 2; // the real service deadline falls after handoff
        submit(&mut g, 0, service, json!([choice])).unwrap();
        assert_eq!((g.now, g.patients[0].status.as_str()), (start, status));
        assert!(g.patients[0].slot.is_empty() && used(&g, 0));
        let due = if service == "exam" {
            g.patients[0].pending_exams[0].due_at
        } else {
            g.patients[0].pending_referral.as_ref().unwrap().due_at
        };
        assert!(due > g.end);
        g.apply(&json!({"kind":"standby_until_event"})).unwrap();
        assert_eq!(g.now, g.end);
        assert!(g.exam_overtime && g.patients[0].exam_followthrough);
        let mut g = Game::load(&serde_json::to_string(&g).unwrap()).unwrap();
        assert!(order(&mut g, 0, "drug").is_err());
        g.apply(&json!({"kind":"standby_until_event"})).unwrap();
        assert_eq!((g.now, g.patients[0].status.as_str()), (due, "active"));
        assert_eq!(g.patients[0].slot, bed);
        assert_eq!(g.patients[0].countdown, remaining - (due - start));
        assert!(used(&g, 0) && !g.patients[0].stabilized);
        order(&mut g, 0, "drug").unwrap();
        assert_eq!(g.patients[0].countdown, remaining - (due - start) - 5);
        assert_eq!(notices(&g, 0), 1);
    }
}

#[test]
fn smart_wait_honors_extended_warning_and_exact_death_once() {
    let mut g = game(&[NMS], "hard"); // 1020 + 55 native minutes + 10 earned
    order(&mut g, 0, "diagnosis").unwrap();
    order(&mut g, 0, "drug").unwrap();
    g.apply(&json!({"kind":"standby_until_event"})).unwrap();
    assert_eq!(
        (g.now, g.patients[0].countdown, g.stats.deaths),
        (1065, 20, 0)
    );
    assert!(g
        .notice_log
        .iter()
        .any(|n| n.patient == Some(0) && n.text.contains("剩余约 20 分钟")));
    g.apply(&json!({"kind":"standby_until_event"})).unwrap();
    assert_eq!(
        (g.now, g.patients[0].countdown, g.stats.deaths),
        (1085, 0, 1)
    );
    let mut g = Game::load(&serde_json::to_string(&g).unwrap()).unwrap();
    assert!(order(&mut g, 0, "device").is_err());
    assert_eq!(
        (g.now, g.stats.deaths, g.patients[0].status.as_str()),
        (1085, 1, "deceased")
    );
    assert_eq!(notices(&g, 0), 1);
}

const REVIEWED_A: &str = "card_hf_shock_02";
const REVIEWED_B: &str = "card_native_valve_endocarditis_01";

fn earned_minutes(p: &Patient) -> i32 {
    p.critical_rescue_extension_minutes
}

fn reviewed_first_module(g: &mut Game, i: usize, kind: &str) {
    order(g, i, "diagnosis").unwrap();
    if kind == "drug" {
        order(g, i, "interview").unwrap();
    }
    order(g, i, kind).unwrap();
}

fn assert_bonus(g: &mut Game, i: usize, kind: &str, amount: i32) {
    let (before, now, coins, correct) = (
        g.patients[i].countdown, g.now, g.coins, g.stats.correct_treatments,
    );
    order(g, i, kind).unwrap();
    assert_eq!(g.patients[i].countdown, before + amount - (g.now - now));
    assert_eq!(earned_minutes(&g.patients[i]), amount);
    assert_eq!((g.coins, g.stats.correct_treatments), (coins, correct));
    assert!(!g.patients[i].stabilized && g.patients[i].settled_score == 0);
    assert!(g.notice_log.iter().any(|n| n.patient == Some(i)
        && n.text == format!("病情暂时稳定，抢救时间 +{amount} 分钟（仍需完成治疗）")));
}

#[test]
fn overlapping_reviewed_joint_second_order_buys_five_minutes_at_each_settlement() {
    for (difficulty, pair) in [
        ("hard", [REVIEWED_A, REVIEWED_B]),
        ("hell", ["card_myocarditis_fulminant_01", "card_pah_rvshock_02"]),
    ] {
        for first in [0, 1] {
            let second = 1 - first;
            let mut g = game(&pair, difficulty);
            let start = g.now;
            assert!(g.patients.iter().all(|p| p.countdown == 55 && !p.critical_rescue_extension_used));
            // Genuine four-action workflow per patient; no editing of clock/windows.
            for (i, bonus) in [(first, 10), (second, 25)] {
                order(&mut g, i, "diagnosis").unwrap();
                order(&mut g, i, "interview").unwrap();
                assert_bonus(&mut g, i, "drug", bonus);
                g = Game::load(&serde_json::to_string(&g).unwrap()).unwrap();
            }
            assert_eq!((earned_minutes(&g.patients[first]), earned_minutes(&g.patients[second])), (10, 25));
            for (i, elapsed) in [(first, 60), (second, 75)] {
                assert_eq!((g.now - start, g.patients[i].countdown), (elapsed, 5));
                order(&mut g, i, "device").unwrap();
                assert!(g.patients[i].stabilized);
                assert_eq!(g.patients[i].settled_score, 45);
            }
            assert_eq!((g.now - start, g.stats.deaths, g.stats.correct_treatments), (90, 0, 2));
        }
    }
}

#[test]
fn overlap_is_constrained_to_two_live_forced_reviewed_joint_patients() {
    for (difficulty, peer, target, third, want) in [
        ("hard", REVIEWED_A, REVIEWED_B, None, 25),
        ("hell", REVIEWED_A, REVIEWED_B, None, 25),
        ("easy", REVIEWED_A, REVIEWED_B, None, 10),
        ("normal", REVIEWED_A, REVIEWED_B, None, 10),
        ("hard", "card_stemi_shock_01", REVIEWED_B, None, 10),
        ("hard", REVIEWED_A, "card_stemi_shock_01", None, 10),
        ("hard", "card_dissection_a_01", REVIEWED_B, None, 10),
        ("hard", REVIEWED_A, "card_dissection_a_01", None, 10),
        ("hard", REVIEWED_A, REVIEWED_B, Some("card_htn_enceph_01"), 10),
        ("hard", REVIEWED_A, REVIEWED_B, Some("card_vt_unstable_01"), 10),
        ("hell", REVIEWED_A, REVIEWED_B, Some("card_htn_enceph_01"), 10),
        // An ordinary Hell crisis expired before the second grant; no longer runnable.
        ("hell", REVIEWED_A, REVIEWED_B, Some("card_vt_unstable_01"), 25),
        ("hard", REVIEWED_A, REVIEWED_B, Some("card_myocarditis_01"), 25),
    ] {
        let mut cases = vec![peer, target];
        cases.extend(third);
        let mut g = game(&cases, difficulty);
        assert!(g.patients[..2].iter().all(|p| p.status == "active"));
        reviewed_first_module(&mut g, 0, "drug");
        order(&mut g, 1, "diagnosis").unwrap();
        order(&mut g, 1, "interview").unwrap();
        assert_bonus(&mut g, 1, "drug", want);
    }

    let mut g = game(&[REVIEWED_A], "hard");
    order(&mut g, 0, "diagnosis").unwrap();
    order(&mut g, 0, "interview").unwrap();
    assert_bonus(&mut g, 0, "drug", 10);
}

#[test]
fn stale_unearned_off_bed_and_dirty_peer_never_amplify_reward() {
    let mut g = game(&["card_torsades_acquired_01", REVIEWED_B], "hard");
    reviewed_first_module(&mut g, 0, "drug");
    order(&mut g, 1, "diagnosis").unwrap();
    order(&mut g, 1, "interview").unwrap();
    let c = g.patients[0].data();
    for scenario in ["unused", "no_amount", "wrong_diagnosis", "unreviewed", "missing_order", "unconfirmed",
        "partial", "wrong_drug", "noncritical", "stabilized", "waiting", "examining",
        "referring", "surgery", "ward_in_progress"] {
        let mut copy = g.clone();
        let p = &mut copy.patients[0];
        match scenario {
            "unused" => p.critical_rescue_extension_used = false,
            "no_amount" => p.critical_rescue_extension_minutes = 0,
            "wrong_diagnosis" => p.correct = Some(false),
            "unreviewed" => p.interviewed = false,
            "missing_order" => {p.drugs.clear(); p.drugs_confirmed = false;},
            "unconfirmed" => p.drugs_confirmed = false,
            "partial" => p.drugs.truncate(1),
            "wrong_drug" => p.drugs = vec![c["decoyDrugIds"][0].as_str().unwrap().to_owned()],
            "noncritical" => p.critical = false,
            "stabilized" => { p.stabilized = true; p.countdown = 0; },
            "waiting" | "examining" | "referring" => {p.status = scenario.into(); p.slot.clear();},
            "surgery" => p.surgery_until = copy.now + 100,
            "ward_in_progress" => p.ward_plan_due_at = copy.now + 100,
            _ => unreachable!(),
        }
        assert_bonus(&mut copy, 1, "drug", 10);
    }
}

#[test]
fn second_grant_is_once_only_and_expires_at_exact_extended_deadline() {
    let mut g = game(&[REVIEWED_A, REVIEWED_B], "hell");
    for i in [0, 1] {
        reviewed_first_module(&mut g, i, "drug");
    }
    assert_eq!(earned_minutes(&g.patients[1]), 25);
    let mut repeated = Game::load(&serde_json::to_string(&g).unwrap()).unwrap();
    let before = repeated.patients[1].countdown;
    order(&mut repeated, 1, "drug").unwrap();
    assert_eq!(repeated.patients[1].countdown, before - 10);
    assert_eq!(earned_minutes(&repeated.patients[1]), 25);
    assert_eq!(repeated.notice_log.iter().filter(|n| n.patient == Some(1) && n.text.contains("抢救时间 +")).count(), 1);
    assert_eq!(repeated.stats.deaths, 1); // A's original +10 deadline is not moved.

    let start = g.now - 60;
    order(&mut g, 0, "device").unwrap();
    assert_eq!(g.patients[1].countdown, 5);
    // Once its first peer has recovered, a new peer must not inherit a second amplified grant.
    let mut third = g.clone();
    third.spawn(index("card_torsades_acquired_01"));
    // Keep the valid +25 peer accessible for the controlled new-arrival branch.
    third.patients[1].countdown = 100;
    let p = third.patients.len() - 1;
    order(&mut third, p, "diagnosis").unwrap();
    order(&mut third, p, "interview").unwrap();
    assert_bonus(&mut third, p, "drug", 10);

    g.apply(&json!({"kind":"standby_until_event"})).unwrap();
    assert_eq!((g.now - start, g.patients[1].status.as_str(), g.stats.deaths), (80, "deceased", 1));
    assert!(order(&mut g, 1, "device").is_err());
}

#[test]
fn valid_device_first_is_eligible_but_partial_wrong_and_unearned_target_modules_are_not() {
    let mut g = game(&["card_torsades_acquired_01", REVIEWED_B], "hard");
    reviewed_first_module(&mut g, 0, "device"); // No interview needed yet for equipment.
    order(&mut g, 1, "diagnosis").unwrap();
    let c = g.patients[1].data();
    for choices in [
        json!([c["correctDeviceIds"][0]]),
        json!([g.options(&g.patients[1])["device"].as_array().unwrap().iter()
            .find(|o| !ids(c, "correctDeviceIds").iter().any(|d| *d == o["id"]))
            .unwrap()["id"]]),
    ] {
        let mut dirty = g.clone();
        submit(&mut dirty, 1, "device", choices).unwrap();
        assert!(!used(&dirty, 1));
        assert_eq!(earned_minutes(&dirty.patients[1]), 0);
    }
    let mut expired = g.clone();
    expired.patients[1].countdown = 0;
    order(&mut expired, 1, "device").unwrap();
    assert_eq!(expired.patients[1].status, "deceased");
    assert!(!used(&expired, 1));
    let mut unreviewed = g.clone();
    assert!(order(&mut unreviewed, 1, "drug").is_err());
    assert!(!used(&unreviewed, 1));
    assert_bonus(&mut g, 1, "device", 25);
}

#[test]
fn ordinary_hell_pair_has_one_reachable_full_rescue_route() {
    let pair = ["ext_endocrinology_ad_bilateral", "ext_endocrinology_hypercal_malignant"];
    for first in [0, 1] {
        let mut g = game(&pair, "hell");
        for i in [first, 1 - first] {
            order(&mut g, i, "diagnosis").unwrap();
            order(&mut g, i, "drug").unwrap();
        }
        assert_eq!(earned_minutes(&g.patients[first]), 10);
        order(&mut g, first, "device").unwrap();
        assert_eq!(g.stats.deaths, 0);
        assert_eq!(g.patients[1 - first].countdown, 5);
        order(&mut g, 1 - first, "device").unwrap();
        assert!(g.patients.iter().all(|p| p.stabilized && p.settled_score == 45));
    }
    for (difficulty, size) in [("hell", 1), ("hard", 2), ("hell", 3)] {
        let mut g = game(&[pair[0],pair[1],pair[0]][..size], difficulty);
        for i in 0..size.min(2) {
            order(&mut g, i, "diagnosis").unwrap();
            order(&mut g, i, "drug").unwrap();
            assert_eq!(earned_minutes(&g.patients[i]), 10);
        }
    }
}
