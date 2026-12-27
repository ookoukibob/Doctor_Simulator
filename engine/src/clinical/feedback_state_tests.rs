use super::*;

fn new_game(id: &str) -> Game {
    let index = all_cases().iter().position(|c| c["id"] == id).unwrap();
    let c = &all_cases()[index];
    let mut g = Game {
        phase: "game".into(), now: 480, end: 1200, next_arrival: 2000,
        department: c["department"].as_str().unwrap().into(),
        difficulty: "hard".into(), ..Game::default()
    };
    g.spawn(index);
    let p = &mut g.patients[0];
    p.critical = false;
    p.countdown = 0;
    p.deterioration = 10000.;
    p.progression = 10000.;
    g
}
fn act(g: &mut Game, kind: &str, choices: &[&str]) {
    g.apply(&json!({"kind":kind,"i":0,"choices":choices})).unwrap();
}
fn feedback(g: &Game) -> V {
    serde_json::to_value(&g.patients[0]).unwrap()["clinical_feedback"].clone()
}
fn diagnosis(g: &mut Game) {
    let id = g.patients[0].data()["correctDiagnosisId"].as_str().unwrap();
    act(g, "diagnosis", &[id]);
}

#[test]
fn persisted_latest_feedback_does_not_depend_on_notifications_or_outcome() {
    let mut g = new_game("ext_general_surgery_perianal_fistula");
    diagnosis(&mut g);
    let rows = g.patients[0].data()["carePlan"].as_array().unwrap();
    let wrong = rows.iter().find(|o| o["correct"] != true).unwrap()["id"].as_str().unwrap();
    let right = rows.iter().find(|o| o["correct"] == true).unwrap()["id"].as_str().unwrap();
    act(&mut g, "care", &[wrong]);
    // Advance the referral clock without standby-triggered random walk-ins.
    g.advance(10, false);
    assert_eq!(g.patients.len(), 1, "referral feedback fixture must not generate unrelated arrivals");
    let f = feedback(&g);
    assert_eq!(f["kind"], "referral");
    assert_eq!(f["text"], "转介方向不符，可重新选择");
    assert_eq!(g.patients[0].outcome, "");
    for _ in 0..100 { g.notify("无关通知".into()); }
    assert_eq!(g.notice_log.len(), 80);
    assert!(!g.notice_log.iter().any(|n| n.text == f["text"]));
    act(&mut g, "physical", &[]);
    assert_eq!(feedback(&g), f);
    act(&mut g, "exam", &["cbc"]);
    g.advance(60, false);
    assert_eq!(g.patients[0].status, "active");
    assert_eq!(feedback(&g), f);
    let mut loaded = Game::load(&serde_json::to_string(&g).unwrap()).unwrap();
    assert_eq!(feedback(&loaded), f);
    assert_eq!(loaded.patients.len(), 1, "feedback fixture must contain only its original patient");
    let new_index = loaded.patients.len();
    loaded.spawn(loaded.patients[0].case);
    assert_eq!(loaded.patients.len(), new_index + 1);
    assert_eq!(loaded.patients[new_index].status, "active");
    assert!(serde_json::to_value(&loaded.patients[new_index]).unwrap()["clinical_feedback"].is_null());
    loaded.apply(&json!({"kind":"diagnosis","i":new_index,"choices":[loaded.patients[new_index].data()["correctDiagnosisId"]]})).unwrap();
    assert_eq!(feedback(&loaded), f);
    act(&mut loaded, "care", &[right]);
    loaded.advance(10, false);
    assert_eq!(loaded.patients.len(), new_index + 1, "retry must not generate unrelated arrivals");
    assert!(feedback(&loaded).is_null());
}

#[test]
fn persisted_feedback_replaced_by_pending_and_successful_orders_and_safe_when_hints_off() {
    let mut g = new_game("gs_appendicitis_01");
    g.apply(&json!({"kind":"settings","settings":{"hintsEnabled":false}})).unwrap();
    let wrong = g.patients[0].data()["diagnosisOptions"].as_array().unwrap().iter()
        .find(|o| o["correct"] != true).unwrap()["id"].as_str().unwrap();
    act(&mut g, "diagnosis", &[wrong]);
    assert_eq!(feedback(&g)["kind"], "diagnosis");
    diagnosis(&mut g);
    assert!(feedback(&g).is_null());
    act(&mut g,"drug",&["ceftriaxone"]);
    act(&mut g,"device",&["infusion_pump"]);
    let f=feedback(&g);
    assert_eq!(f["kind"],"treatment");
    assert!(f["text"].as_str().unwrap().contains("药物方案不完整"));
    assert!(!f["text"].as_str().unwrap().contains("0.9%氯化钠注射液"));
    assert!(f["hint_text"].as_str().unwrap().contains("0.9%氯化钠注射液"));
    assert!(!g.notice_log.last().unwrap().text.contains("0.9%氯化钠注射液"));
    g.apply(&json!({"kind":"settings","settings":{"hintsEnabled":true}})).unwrap();
    assert_eq!(feedback(&g), f);
    g.apply(&json!({"kind":"settings","settings":{"hintsEnabled":false}})).unwrap();
    assert_eq!(g.view()["patients"][0]["clinical_feedback"]["text"], f["text"]);
    act(&mut g,"device",&["surgical_tray","monitor_multi"]);
    assert!(feedback(&g).is_null(), "new pending order must clear prior failure");
    act(&mut g,"drug",&["ceftriaxone","metronidazole","ns_iv"]);
    assert_eq!(g.patients[0].outcome,"improved");
    assert!(feedback(&g).is_null());
}

#[test]
fn complete_with_risky_or_extra_orders_keeps_scoring_and_warns_when_improved() {
    let mut g=new_game("gs_appendicitis_01");
    diagnosis(&mut g);
    act(&mut g,"drug",&["ceftriaxone","metronidazole","ns_iv","omeprazole"]);
    act(&mut g,"device",&["surgical_tray","monitor_multi","infusion_pump"]);
    assert_eq!(g.patients[0].outcome,"improved");
    assert_eq!(g.patients[0].settled_score,35);
    assert_eq!(g.patients[0].harmful,1);
    assert_eq!(feedback(&g)["kind"],"treatment");
    let text=feedback(&g)["text"].as_str().unwrap().to_owned();
    assert!(text.contains("风险") && text.contains("额外") && text.contains("1 项"),"{text}");
    assert_eq!(g.notice_log.last().unwrap().text,text);

    let mut g=new_game("ext_nephrology_aki_obstruction");diagnosis(&mut g);
    let mut required=ids(g.patients[0].data(),"correctDeviceIds");
    required.push("infusion_pump".into());
    let choices=required.iter().map(String::as_str).collect::<Vec<_>>();
    act(&mut g,"device",&choices);
    assert_eq!(g.patients[0].settled_score,25);
    let f=feedback(&g);
    assert_eq!(f["kind"],"treatment");
    assert!(f["text"].as_str().unwrap().contains("额外"));
}

#[test]
fn unsupported_and_ward_feedback_persist_with_safe_old_save_default() {
    let mut g=new_game("psy_acute_toxic_delirium_huang");
    diagnosis(&mut g);
    act(&mut g,"ward_plan",&["diazepam_iv"]);
    assert_eq!(feedback(&g)["kind"],"ward");
    assert!(feedback(&g)["text"].as_str().unwrap().contains("条件未齐"));
    act(&mut g,"device",&["monitor_multi"]);
    assert_eq!(feedback(&g)["kind"],"ward");
    assert!(feedback(&g)["text"].as_str().unwrap().contains("未选全"));
    act(&mut g,"device",&["monitor_multi","bp_monitor","pulse_oximeter"]);
    assert!(feedback(&g).is_null());
    let mut old=serde_json::to_value(&g).unwrap();
    old["patients"][0].as_object_mut().unwrap().remove("clinical_feedback");
    let loaded=Game::load(&old.to_string()).unwrap();
    assert!(feedback(&loaded).is_null());

    let mut g=new_game("psy_anxiety_01");
    act(&mut g,"care",&["unplanned_referral"]);
    assert_eq!(feedback(&g)["kind"],"referral");
    assert!(feedback(&g)["text"].as_str().unwrap().contains("本病例无需评估转介"));
    act(&mut g,"reassess",&["unplanned_observation"]);
    assert_eq!(feedback(&g)["kind"],"reassessment");
    assert!(feedback(&g)["text"].as_str().unwrap().contains("本病例无需留观"));
}

// Independent successful actions must not erase warnings about submitted orders.
#[test]
fn settled_order_warning_survives_reconfirmed_diagnosis_and_correct_surgery() {
    let mut g = new_game("gs_appendicitis_01");
    diagnosis(&mut g);
    act(&mut g,"drug",&["ceftriaxone","metronidazole","ns_iv","omeprazole"]);
    act(&mut g,"device",&["surgical_tray","monitor_multi","infusion_pump"]);
    let f = feedback(&g);
    let score = g.patients[0].settled_score;
    let drugs = g.patients[0].settled_drugs.clone();
    let devices = g.patients[0].settled_devices.clone();
    assert_eq!(f["kind"],"treatment");
    diagnosis(&mut g);
    assert_eq!(feedback(&g),f,"same diagnosis does not change the already settled risky prescription");
    assert_eq!(g.patients[0].settled_score,score);
    assert_eq!(g.patients[0].settled_drugs,drugs);
    assert_eq!(g.patients[0].settled_devices,devices);
    let surgery = surgery_plan(g.patients[0].data())["correctId"].as_str().unwrap();
    act(&mut g,"surgery",&[surgery]);
    assert_eq!(feedback(&g),f);
    g.advance(180,false);
    assert!(g.patients[0].surgery_done);
    assert_eq!(feedback(&g),f,"a correct surgery does not resolve the prescription warning");
}

#[test]
fn ward_monitoring_warning_survives_correct_consult_until_monitoring_is_retried() {
    let mut g = new_game("psy_acute_toxic_delirium_huang");
    diagnosis(&mut g);
    act(&mut g,"device",&["monitor_multi"]);
    let f=feedback(&g);
    assert_eq!(f["kind"],"ward");
    let dept = g.patients[0].data()["wardConsultDeptIds"][0].as_str().unwrap();
    act(&mut g,"consult",&[dept]);
    assert!(g.patients[0].consulted);
    assert_eq!(feedback(&g),f,"consult does not complete the initial monitoring");
    act(&mut g,"device",&["monitor_multi","bp_monitor","pulse_oximeter"]);
    assert!(feedback(&g).is_null());
}

#[test]
fn completed_monitoring_extra_warning_survives_referral_and_reassessment() {
    let mut g = new_game("exp_psy_acute_hypona_rowing");
    diagnosis(&mut g);
    act(&mut g,"device",&["monitor_multi","glucometer","ecg_machine"]);
    let f=feedback(&g);
    assert_eq!(f["kind"],"treatment");
    assert!(f["text"].as_str().unwrap().contains("额外"));
    assert!(!f["text"].as_str().unwrap().contains("仍需评估转介"), "persist only the lasting warning, not a transient prerequisite");
    act(&mut g,"care",&["assessment"]);
    assert_eq!(feedback(&g),f,"pending referral doesn't undo unrelated monitoring warning");
    g.advance(10, true);
    assert_eq!(g.patients[0].outcome,"improved");
    assert_eq!(g.patients[0].settled_score,45);
    assert_eq!(feedback(&g),f,"completed referral doesn't undo extra settled monitoring order");
    if !g.patients[0].slot.starts_with("wd-") { act(&mut g,"admit",&[]); }
    act(&mut g,"interview",&[]);
    act(&mut g,"exam",&["cmp","plasma_osmo"]);
    g.advance(60,false);
    assert!(g.patients[0].reassessment_requirements().is_empty());
    let right=g.patients[0].data()["reassessment"]["options"].as_array().unwrap()
        .iter().find(|r|r["points"]==10).unwrap()["id"].as_str().unwrap();
    act(&mut g,"reassess",&[right]);
    assert_eq!(g.patients[0].reassessment_result["points"],10);
    assert_eq!(feedback(&g),f);
}

#[test]
fn incomplete_orders_report_extra_instruments_without_leaking_missing_names() {
    let mut g=new_game("gs_appendicitis_01");
    diagnosis(&mut g);
    act(&mut g,"drug",&["ceftriaxone"]);
    act(&mut g,"device",&["infusion_pump"]);
    let f=feedback(&g);
    let text=f["text"].as_str().unwrap();
    assert!(text.contains("缺少必需") && text.contains("额外仪器 1 项"),"{text}");
    assert!(!text.contains("多参数监护仪（心电监护）"));
}
