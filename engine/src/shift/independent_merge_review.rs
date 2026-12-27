use super::*;
fn fresh() -> Game {
    Game {phase:"game".into(),now:480,end:1020,level:1,department:"psychiatry".into(),mode:"endless".into(),..Game::default()}
}
#[test]
fn return_must_claim_last_bed_before_simultaneous_walkin() {
    let mut g=fresh();
    for _ in 0..g.outpatient_capacity() {g.spawn(0);}
    g.patients[0].status="examining".into(); g.patients[0].slot.clear();
    g.patients[0].pending_exams = vec![PendingExam {id:"tsh".into(),due_at:485}];
    g.next_arrival=485;
    g.apply(&json!({"kind":"standby_until_event"})).unwrap();
    assert_eq!(g.now,485);
    assert_eq!(g.patients.len(),10);
    assert_eq!(g.patients[0].exams.len(),1);
    assert_eq!((&g.patients[0].status, &g.patients[9].status),(&"active".to_string(),&"waiting".to_string()), "return/new slots: {:?}/{:?}", g.patients[0].slot,g.patients[9].slot);
}

fn surgery_crossing() -> Game { surgery_crossing_with_diagnosis(true) }

fn surgery_crossing_with_diagnosis(diagnosed: bool) -> Game {
    let mut g=fresh();
    let i=all_cases().iter().position(|c| surgery_plan(c)["correctId"].is_string()).unwrap();
    g.department=all_cases()[i]["department"].as_str().unwrap().to_owned();
    g.next_arrival=0;
    g.spawn(i);
    let p=&mut g.patients[0];
    p.name="carry-A".into(); p.status="active".into();p.slot="wd-01".into();
    p.critical=false; p.stabilized=false;
    p.surgery_id=surgery_plan(p.data())["correctId"].as_str().unwrap().into();
    p.surgery_until=g.now+20;
    // A previous wrong operation and diagnosis booked before handoff.
    p.wrong_surgeries=1;p.shift_wrong_surgeries=1;g.stats.wrong_surgeries=1;
    if diagnosed {
        p.diagnosis=p.data()["correctDiagnosisId"].as_str().unwrap().into();
        p.correct=Some(true);p.diag_rewarded=true;
        p.current_shift_diagnosis=Some(true);
        g.stats.correct_diagnoses=1;
    }
    g.finish(false);
    g.apply(&json!({"kind":"next"})).unwrap();
    assert_eq!((g.stats.wrong_surgeries,g.stats.correct_diagnoses),(0,0));
    g
}
#[test]
fn carry_correction_must_not_refund_another_patients_wrong_operation() {
    let mut g=surgery_crossing();
    // B actually incurs one wrong operation this shift before A's correction finishes.
    g.patients[1].surgery_until=g.now; g.patients[1].surgery_id=all_surgeries().iter().map(|v|v["id"].as_str().unwrap())
        .find(|id|surgery_plan(g.patients[1].data())["correctId"]!=*id).unwrap().into();
    g.settle_surgery(1);
    assert_eq!(g.stats.wrong_surgeries,1);
    let due=g.patients[0].surgery_until;
    g.advance_to(due,doctor::Activity::Reconfirm,false);
    assert_eq!(g.stats.successful_surgeries,1);
    assert_eq!(g.patients[1].wrong_surgeries,1);
    assert_eq!(g.stats.wrong_surgeries,1,"B's wrong operation is unrelated to A's old operation");
}
#[test]
fn carry_reconfirmation_must_not_earn_second_correct_diagnosis() {
    let mut g=surgery_crossing();
    let due=g.patients[0].surgery_until;
    let id=g.patients[0].diagnosis.clone();
    g.advance_to(due,doctor::Activity::Reconfirm,false);
    g.apply(&json!({"kind":"diagnosis","i":0,"choices":[id]})).unwrap();
    assert_eq!(g.stats.correct_diagnoses,0,"same visit and unchanged previous-shift diagnosis");
}
#[test]
fn exam_only_extension_cannot_start_unrelated_business_after_cap() {
    let mut g=fresh();
    for _ in 0..2 {g.spawn(0);}
    let clock=g.now;
    for p in &mut g.patients {p.critical=false;p.deterioration=9999.;p.progression=9999.;}
    let p=&mut g.patients[0];
    p.status="examining".into();p.slot.clear();
    p.pending_exams=vec![PendingExam{id:"tsh".into(),due_at:clock+80}];
    g.end=clock+5;
    g.advance_to(g.end,doctor::Activity::Reconfirm,false);
    assert_eq!((g.phase.as_str(),g.overtime,g.exam_overtime),("game",false,true));
    g.advance_to(g.end+61,doctor::Activity::Reconfirm,false);
    assert!(g.patients[0].exam_followthrough && !g.patients[1].exam_followthrough);
    let coins=g.coins;
    assert!(g.apply(&json!({"kind":"physical","i":1})).is_err(),"unrelated patient can earn coins for new business at end+61");
    assert_eq!(coins,g.coins);
    g.advance_to(g.end+65,doctor::Activity::Reconfirm,false);
    assert!(g.apply(&json!({"kind":"physical","i":1})).is_err());
    g.advance_to(clock+80,doctor::Activity::Reconfirm,false);
    let after_exam = g.coins;
    g.apply(&json!({"kind":"physical","i":0})).unwrap();
    assert_eq!(g.coins,after_exam+10);
    g.apply(&json!({"kind":"discharge","i":0})).unwrap();
    assert_eq!(g.phase,"handoff");
}

#[test]
fn exam_return_claims_same_minute_death_bed_before_ordinary_waiter() {
    let mut g = fresh();
    for _ in 0..=g.outpatient_capacity() { g.spawn(0); }
    g.patients[0].slot.clear();
    g.patients[0].status = "examining".into();
    g.patients[0].pending_exams = vec![PendingExam{id:"tsh".into(),due_at:485}];
    let mut ordinary = g.patients[0].clone();
    ordinary.status="waiting".into(); ordinary.pending_exams.clear(); ordinary.spawn=479;
    g.patients[9]=ordinary;
    let mut blocker=g.patients[1].clone();
    blocker.slot="op-01".into(); blocker.critical=true; blocker.stabilized=false; blocker.countdown=5;
    g.patients.push(blocker);
    g.advance_to(485,doctor::Activity::Standby,true);
    assert_eq!(g.stats.deaths,1);
    assert_eq!(g.patients[0].slot,"op-01");
    assert_eq!(g.patients[9].status,"waiting");
}

#[test]
fn same_minute_referral_and_exam_both_join_return_queue_before_bed_allocation() {
    let mut g = fresh();
    let referral_case=all_cases().iter().position(|c| c["id"]=="exp_psy_old_carpenter").unwrap();
    g.spawn(referral_case);
    g.patients[0].slot="wd-01".into();
    g.patients[0].admitted=true;
    g.apply(&json!({"kind":"care","i":0,"choices":["assessment"]})).unwrap();
    let due=g.patients[0].pending_referral.as_ref().unwrap().due_at;
    g.spawn(0);
    let exam=&mut g.patients[1];exam.status="examining".into();exam.slot.clear();exam.exam_from_ward=true;
    exam.pending_exams=vec![PendingExam{id:"tsh".into(),due_at:due}];
    // Referral index wins the original queue's tie-breaking rule; exam cannot
    // claim the sole ward vacancy before referral is actually queued.
    for bed in 2..=6 {
        let mut p=g.patients[1].clone();p.pending_exams.clear();
        p.status="active".into();p.slot=format!("wd-{bed:02}");g.patients.push(p);
    }
    for bed in 1..=g.outpatient_capacity() {
        let mut p=g.patients[1].clone();p.pending_exams.clear();
        p.status="active".into();p.slot=format!("op-{bed:02}");g.patients.push(p);
    }
    g.advance_to(due,doctor::Activity::Standby,true);
    assert_eq!(g.now,due);
    assert!(g.patients[0].pending_referral.is_none() && g.patients[1].pending_exams.is_empty());
    assert_eq!(g.patients[0].slot,"wd-01");
    assert_eq!(g.patients[1].status,"waiting");
}

#[test]
fn carried_diagnosis_correction_never_spends_another_visits_credit() {
    let mut g = surgery_crossing();
    g.next_arrival=0;
    let due=g.patients[0].surgery_until;
    g.advance_to(due,doctor::Activity::Reconfirm,false);
    let correct_a=g.patients[0].diagnosis.clone();
    let wrong_a=g.options(&g.patients[0])["diagnosis"].as_array().unwrap().iter().map(|v|v["id"].as_str().unwrap()).find(|id|*id!=correct_a).unwrap().to_owned();
    let correct_b=g.patients[1].data()["correctDiagnosisId"].as_str().unwrap().to_owned();
    g.apply(&json!({"kind":"diagnosis","i":1,"choices":[correct_b]})).unwrap();
    assert_eq!(g.stats.correct_diagnoses,1);
    g.apply(&json!({"kind":"diagnosis","i":0,"choices":[wrong_a]})).unwrap();
    assert_eq!((g.stats.correct_diagnoses,g.stats.wrong_diagnoses),(1,1));
    let coins=g.coins;let combo=g.diag_streak;
    let mut g=Game::load(&serde_json::to_string(&g).unwrap()).unwrap();
    g.apply(&json!({"kind":"diagnosis","i":0,"choices":[correct_a]})).unwrap();
    assert_eq!((g.stats.correct_diagnoses,g.stats.wrong_diagnoses),(1,0));
    assert_eq!((g.coins,g.diag_streak),(coins,combo));
}

#[test]
fn genuinely_undiagnosed_carried_surgery_earns_first_diagnosis_once() {
    let mut pre=surgery_crossing_with_diagnosis(false);
    pre.next_arrival=0;
    let due=pre.patients[0].surgery_until;
    pre.advance_to(due,doctor::Activity::Reconfirm,false);
    let correct=pre.patients[0].data()["correctDiagnosisId"].as_str().unwrap().to_owned();
    let coins=pre.coins;
    for _ in 0..2 {pre.apply(&json!({"kind":"diagnosis","i":0,"choices":[correct]})).unwrap();}
    assert_eq!(pre.stats.correct_diagnoses,1);
    assert_eq!(pre.coins,coins+15);
}

#[test]
fn same_shift_surgery_correction_refunds_only_own_current_wrong_orders() {
    let mut g=surgery_crossing();
    let i=g.patients[0].case;
    g.next_arrival=0;
    g.patients[0].surgery_until=g.now;
    let wrong=all_surgeries().iter().map(|v|v["id"].as_str().unwrap())
        .find(|id|surgery_plan(g.patients[0].data())["correctId"]!=*id).unwrap().to_owned();
    g.patients[0].surgery_id=wrong.clone();
    g.settle_surgery(0);
    g.patients[1].surgery_id=all_surgeries().iter().map(|v|v["id"].as_str().unwrap())
        .find(|id|surgery_plan(g.patients[1].data())["correctId"]!=*id).unwrap().to_owned();
    g.patients[1].surgery_until=g.now;
    g.settle_surgery(1);
    assert_eq!(g.stats.wrong_surgeries,2);
    let mut g=Game::load(&serde_json::to_string(&g).unwrap()).unwrap();
    g.patients[0].surgery_until=g.now;g.patients[0].surgery_id=surgery_plan(&all_cases()[i])["correctId"].as_str().unwrap().to_owned();
    g.settle_surgery(0);
    assert_eq!((g.stats.wrong_surgeries,g.patients[1].wrong_surgeries),(1,1));
    assert_eq!(g.patients[0].wrong_surgeries,0);
    assert_eq!(g.patients[0].surgery_history.len(),2);
}
