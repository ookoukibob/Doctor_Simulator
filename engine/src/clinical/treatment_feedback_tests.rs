use super::*;

const APPENDIX_DRUGS: &[&str] = &["ceftriaxone", "metronidazole", "ns_iv"];
const APPENDIX_DEVICES: &[&str] = &["surgical_tray", "monitor_multi"];
const MISSING_DRUG: &str = "核心对因药物";
const MISSING_MONITOR: &str = "缺少必需的监护类仪器";
const MISSING_OTHER: &str = "缺少必需的其他仪器";
const APPENDIX_NAMES: &[&str] = &[
    "0.9%氯化钠注射液",
    "外科操作器械包（手术准备/清创缝合及引流）",
    "多参数监护仪（心电监护）",
];

fn game_for(case_id: &str, hints: bool) -> Game {
    let case = all_cases().iter().position(|c| c["id"] == case_id).unwrap();
    let c = &all_cases()[case];
    let mut g = Game {
        phase: "game".into(),
        now: 480,
        end: 1020,
        next_arrival: 1000,
        department: c["department"].as_str().unwrap().into(),
        difficulty: "hard".into(),
        ..Game::default()
    };
    g.spawn(case);
    g.apply(&json!({"kind":"settings","settings":{"hintsEnabled":hints}}))
        .unwrap();
    g.apply(&json!({"kind":"diagnosis","i":0,"choices":[c["correctDiagnosisId"]]}))
        .unwrap();
    g
}

// An order isn't evaluated until both required sides are confirmed. Identify its
// actual emitted notice, not the patient's much less specific outcome label.
fn settle(g: &mut Game, drugs: &[&str], devices: &[&str], device_first: bool) -> String {
    let orders = if device_first {
        [("device", devices), ("drug", drugs)]
    } else {
        [("drug", drugs), ("device", devices)]
    };
    g.apply(&json!({"kind":orders[0].0,"i":0,"choices":orders[0].1}))
        .unwrap();
    assert_eq!(g.patients[0].drugs_confirmed, !device_first);
    assert_eq!(g.patients[0].devices_confirmed, device_first);
    let next_notice = g.next_notice_id;
    g.apply(&json!({"kind":orders[1].0,"i":0,"choices":orders[1].1}))
        .unwrap();
    let p = &g.patients[0];
    assert!(!p.drugs_confirmed && !p.devices_confirmed);
    assert!(p.drugs.is_empty() && p.devices.is_empty());
    assert_eq!(p.settled_drugs, drugs);
    assert_eq!(p.settled_devices, devices);
    g.notice_log
        .iter()
        .find(|n| n.id > next_notice && n.kind == "change" && n.patient == Some(0))
        .unwrap()
        .text
        .clone()
}

#[test]
fn appendicitis_original_three_orders_report_both_missing_sides_without_names() {
    for (devices, missing_monitor) in [
        (&["infusion_pump"][..], true),
        (&["monitor_multi", "infusion_pump"][..], false),
        (&["portable_us"][..], true),
    ] {
        let mut g = game_for("gs_appendicitis_01", false);
        let feedback = settle(&mut g, &APPENDIX_DRUGS[..2], devices, false);
        assert!(feedback.contains(MISSING_DRUG), "{feedback}");
        assert_eq!(
            feedback.contains(MISSING_MONITOR),
            missing_monitor,
            "{feedback}"
        );
        assert!(feedback.contains(MISSING_OTHER), "{feedback}");
        assert!(
            APPENDIX_NAMES.iter().all(|n| !feedback.contains(n)),
            "{feedback}"
        );
        // These submissions include an extra device and were worsened in hard mode.
        assert_eq!(g.patients[0].outcome, "worsened");
        assert_eq!(g.stats.wrong_treatments, 1);
        assert_eq!(g.stats.correct_treatments, 0);
    }
}

#[test]
fn appendicitis_single_side_gaps_and_complete_orders_are_distinguished() {
    for (drugs, devices, want_drug, want_monitor, want_other) in [
        (&APPENDIX_DRUGS[..2], APPENDIX_DEVICES, true, false, false),
        (APPENDIX_DRUGS, &APPENDIX_DEVICES[..1], false, true, false),
        (APPENDIX_DRUGS, &APPENDIX_DEVICES[1..], false, false, true),
        (APPENDIX_DRUGS, APPENDIX_DEVICES, false, false, false),
    ] {
        let mut g = game_for("gs_appendicitis_01", false);
        let coins = g.coins;
        let feedback = settle(&mut g, drugs, devices, true);
        assert_eq!(feedback.contains(MISSING_DRUG), want_drug, "{feedback}");
        assert_eq!(
            feedback.contains(MISSING_MONITOR),
            want_monitor,
            "{feedback}"
        );
        assert_eq!(feedback.contains(MISSING_OTHER), want_other, "{feedback}");
        assert!(
            APPENDIX_NAMES.iter().all(|n| !feedback.contains(n)),
            "{feedback}"
        );
        assert_eq!(g.stats.wrong_treatments, 0);
        if want_drug || want_monitor || want_other {
            assert_eq!(g.patients[0].outcome, "partial");
            assert_eq!(g.stats.correct_treatments, 0);
            assert_eq!(g.coins, coins);
        } else {
            assert_eq!(g.patients[0].outcome, "improved");
            assert_eq!(g.patients[0].settled_score, 45);
            assert_eq!(g.stats.correct_treatments, 1);
            assert!(g.coins > coins);
        }
    }
}

#[test]
fn appendicitis_feedback_names_only_missing_items_while_hints_enabled() {
    let mut g = game_for("gs_appendicitis_01", true);
    let feedback = settle(&mut g, &APPENDIX_DRUGS[..2], &["monitor_multi"], false);
    assert!(feedback.contains("0.9%氯化钠注射液"), "{feedback}");
    assert!(feedback.contains("外科操作器械包（手术准备/清创缝合及引流）"), "{feedback}");
    assert!(
        !feedback.contains("多参数监护仪（心电监护）") && !feedback.contains("甲硝唑片"),
        "{feedback}"
    );
    g.apply(&json!({"kind":"settings","settings":{"hintsEnabled":false}}))
        .unwrap();
    let feedback = settle(&mut g, &APPENDIX_DRUGS[..2], &["monitor_multi"], false);
    assert!(
        feedback.contains(MISSING_DRUG) && feedback.contains(MISSING_OTHER),
        "{feedback}"
    );
    assert!(
        APPENDIX_NAMES.iter().all(|n| !feedback.contains(n)),
        "{feedback}"
    );
    assert!(
        g.used_hints,
        "Turning hints off must not undo the shift's hint penalty"
    );
    let feedback = settle(&mut g, &APPENDIX_DRUGS[..2], &["infusion_pump"], false);
    assert!(feedback.contains(MISSING_MONITOR), "{feedback}");
}

#[test]
fn missing_feedback_keeps_decoy_warning_first_even_with_hints() {
    let mut g = game_for("gs_appendicitis_01", true);
    let feedback = settle(
        &mut g,
        &["ceftriaxone", "omeprazole"],
        &["infusion_pump"],
        false,
    );
    assert!(feedback.contains("处方包含不适用或存在风险"), "{feedback}");
    assert!(
        !feedback.contains(MISSING_DRUG)
            && !feedback.contains(MISSING_OTHER)
            && !feedback.contains(MISSING_MONITOR),
        "{feedback}"
    );
    assert!(
        APPENDIX_NAMES.iter().all(|n| !feedback.contains(n)),
        "{feedback}"
    );
    assert_eq!(g.patients[0].outcome, "worsened");
    assert_eq!(g.stats.wrong_treatments, 1);
}

#[test]
fn missing_feedback_guides_one_compatible_alternative_and_preserves_its_score() {
    let mut g = game_for("card_ant_stemi_01", true);
    let drugs = &["aspirin", "heparin", "clopidogrel"];
    let feedback = settle(&mut g, drugs, &["monitor_multi"], false);
    assert!(
        feedback.contains(MISSING_DRUG) && feedback.contains(MISSING_MONITOR),
        "{feedback}"
    );
    // Two valid completions exist for this subset of the alternative route;
    // the guidance must choose one, not unite all four authored combinations.
    assert_ne!(
        feedback.contains("阿托伐他汀钙片"),
        feedback.contains("瑞舒伐他汀钙片"),
        "{feedback}"
    );
    assert!(!feedback.contains("替格瑞洛片"), "{feedback}");
    assert!(feedback.contains("心电图机（ECG）"), "{feedback}");
    assert_eq!(g.patients[0].outcome, "partial");
    // Each alternative submission is independent; repeatedly waiting on this
    // critical patient's orders could otherwise exhaust the rescue deadline.
    let mut g = game_for("card_ant_stemi_01", true);
    let feedback = settle(
        &mut g,
        &["aspirin", "heparin", "clopidogrel", "rosuvastatin"],
        &["monitor_multi"],
        false,
    );
    assert!(
        !feedback.contains(MISSING_DRUG) && feedback.contains(MISSING_MONITOR),
        "{feedback}"
    );
    assert_eq!(g.patients[0].outcome, "partial");
    let mut g = game_for("card_ant_stemi_01", true);
    settle(
        &mut g,
        &["aspirin", "heparin", "clopidogrel", "rosuvastatin"],
        &["monitor_multi", "ecg_machine"],
        false,
    );
    assert_eq!(g.patients[0].outcome, "improved");
    assert_eq!(g.patients[0].treatment_tier, "effective");
    assert_eq!(g.patients[0].settled_score, 45);
}

#[test]
fn missing_feedback_does_not_suggest_adding_to_incompatible_regimen() {
    let mut g = game_for("card_ant_stemi_01", true);
    let feedback = settle(
        &mut g,
        &["aspirin", "clopidogrel", "ticagrelor"],
        &["monitor_multi"],
        false,
    );
    assert!(
        feedback.contains(MISSING_DRUG) && feedback.contains(MISSING_MONITOR),
        "{feedback}"
    );
    assert!(feedback.contains("重新配伍"), "{feedback}");
    assert!(
        !feedback.contains("阿托伐他汀钙片")
            && !feedback.contains("瑞舒伐他汀钙片")
            && !feedback.contains("肝素"),
        "{feedback}"
    );
    assert_eq!(g.patients[0].outcome, "worsened");
    assert_eq!(g.stats.wrong_treatments, 1);
}

#[test]
fn missing_device_only_care_feedback_does_not_invent_medication_route() {
    let mut g = game_for("ext_nephrology_aki_obstruction", false);
    let next_notice = g.next_notice_id;
    g.apply(&json!({"kind":"device","i":0,"choices":["urine_monitor"]}))
        .unwrap();
    let feedback = &g
        .notice_log
        .iter()
        .find(|n| n.id > next_notice && n.kind == "change" && n.patient == Some(0))
        .unwrap()
        .text;
    assert!(feedback.contains(MISSING_OTHER), "{feedback}");
    assert!(
        !feedback.contains(MISSING_DRUG)
            && !feedback.contains(MISSING_MONITOR)
            && !feedback.contains("导尿包"),
        "{feedback}"
    );
    assert_eq!(g.patients[0].outcome, "partial");
    assert_eq!(g.stats.wrong_treatments, 0);
}
