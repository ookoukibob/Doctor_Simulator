use super::*;
use super::arrivals::{arrival_totals, normal_critical_scale};

fn day() -> Game {
    Game {
        phase: "game".into(),
        level: 1,
        critical_enabled: true,
        now: 480,
        end: 1020,
        ..Game::default()
    }
}

fn examining(countdown: i32, orders: &[(&str, i32)]) -> Game {
    let mut g = day();
    g.spawn(1);
    let p = &mut g.patients[0];
    assert!(p.critical);
    p.countdown = countdown;
    p.status = "examining".into();
    p.slot.clear();
    p.pending_exams = orders
        .iter()
        .map(|&(id, after)| PendingExam {
            id: id.into(),
            due_at: g.now + after,
        })
        .collect();
    g
}



#[test]
fn merge_boundary_rest_before_terminal_deaths_and_business_events() {
    let mut g = day();
    g.doctor.adjust(35,0,0,0);
    let before = serde_json::to_value(&g.doctor).unwrap()["stress"].as_i64().unwrap();
    for _ in 0..2 { g.spawn(1); let p = g.patients.last_mut().unwrap(); p.critical = true; p.countdown = 5; }
    g.next_arrival = g.now + 5;
    g.advance(15,true);
    assert_eq!((g.now,g.phase.as_str(),g.stats.deaths,g.patients.len()),(485,"fail",2,2));
    assert_eq!(serde_json::to_value(&g.doctor).unwrap()["stress"],before-1);
}

#[test]
fn merge_surgery_cannot_settle_early_even_from_internal_caller() {
    let mut g = day();
    g.spawn(1);
    let p = &mut g.patients[0];
    p.surgery_id = "burr_hole_drainage".into(); p.surgery_until = 485; p.surgery_done = true;
    g.settle_surgery(0);
    assert_eq!((g.patients[0].surgery_until,g.stats.redundant_surgeries),(485,0));
    g.advance_to(485,doctor::Activity::Reconfirm,false);
    g.settle_surgery(0);
    assert_eq!((g.patients[0].surgery_until,g.stats.redundant_surgeries),(0,1));
}

#[test]
fn merge_multiple_scheduled_arrivals_in_one_action() {
    let mut g = day();
    g.critical_enabled = false;
    g.next_arrival = 481;
    g.advance_to(630,doctor::Activity::Reconfirm,false);
    let times: Vec<_> = g.patients.iter().map(|p| p.spawn).collect();
    assert!(times.len()>=3);
    assert_eq!(times[0],481);
    assert!(times.windows(2).all(|t| (40..=70).contains(&(t[1]-t[0]))));
    assert!((40..=70).contains(&(g.next_arrival-times.last().unwrap())));
}

#[test]
fn merge_diagnosis_exhaustion_keeps_original_time() {
    let mut g = examining(8, &[("tsh", 3)]);
    g.doctor.adjust(89, 0, 0, 0);
    g.advance_for(10, doctor::Activity::Diagnosis { correct:false });
    assert_eq!((g.phase.as_str(), g.now), ("fail", 480));
    assert_eq!(g.patients[0].countdown, 8);
    assert!(g.patients[0].exams.is_empty());
}

#[test]
fn merge_work_standby_and_night_units() {
    let mut g = examining(90, &[("tsh", 2)]);
    g.level = 2;
    g.doctor.adjust(40,0,0,0);
    let mut separate = g.clone();
    let s = |g:&Game| serde_json::to_value(&g.doctor).unwrap()["stress"].as_i64().unwrap();
    let before = s(&g);
    g.advance_to(490, doctor::Activity::Work, false);
    assert_eq!(s(&g), before + 3);
    separate.advance_to(482, doctor::Activity::Work, false);
    separate.advance_to(485, doctor::Activity::Work, false);
    assert_eq!(s(&separate), before);
    separate.advance_to(487, doctor::Activity::Standby, false);
    assert_eq!(s(&separate), before);
    separate.advance_to(490, doctor::Activity::Standby, false);
    assert_eq!(s(&separate), before - 1);
}

#[test]
fn merge_dual_overtime_boundaries() {
    let mut g = examining(500, &[("tsh", 60), ("cbc", 65)]);
    g.end = g.now;
    g.overtime = true;
    g.register_exam_followthrough();
    g.spawn(1);
    g.patients[1].critical = true;
    g.patients[1].countdown = 500;
    let end = g.end;
    g.advance_to(end + 100, doctor::Activity::Reconfirm, false);
    assert_eq!((g.now, g.overtime, g.exam_overtime, g.stats.unstable_prognosis), (end+60,false,true,1));
    assert_eq!(g.patients[0].exams.len(), 1);
    g.advance_to(end+61, doctor::Activity::Reconfirm, false);
    assert_eq!(g.now,end+61);
    assert!(g.apply(&json!({"kind":"physical","i":1})).is_err(), "no resuming non-eligible rescue");
    g.advance_to(end+65, doctor::Activity::Reconfirm, false);
    assert_eq!((g.patients[0].status.as_str(),g.patients[0].exams.len()),("active",2));
    assert_eq!(g.stats.unstable_prognosis,1);
    g.apply(&json!({"kind":"discharge","i":0})).unwrap();
    assert_eq!((g.phase.as_str(),g.stats.unstable_prognosis),("handoff",1));
}

#[test]
fn merge_preop_surgery_timeline() {
    let mut g = day();
    g.difficulty = "hard".into();
    g.spawn(1);
    let p = &mut g.patients[0];
    p.critical = true; p.stabilized = false; p.countdown = 100;
    p.surgery_done = true; // Redundant operation leaves the running clinical window intact.
    let start = g.now;
    let prep = g.minutes(10);
    assert_ne!(prep,10);
    let duration = all_surgeries().iter().find(|s| s["id"] == "burr_hole_drainage").unwrap()["durationMin"].as_i64().unwrap() as i32;
    g.apply(&json!({"kind":"surgery","i":0,"choices":["burr_hole_drainage"]})).unwrap();
    let due = start+prep+duration;
    assert_eq!((g.now, g.patients[0].countdown, g.patients[0].surgery_until), (start+prep,100-prep,due));
    g.advance_to(due+3, doctor::Activity::Reconfirm, false);
    assert_eq!((g.patients[0].countdown,g.stats.redundant_surgeries),(100-prep-3,1));
}

#[test]
fn merge_multi_patient_carryover() {
    // End a day halfway through a scaled preparation. One additional case
    // is already in the operating room with its first treatment recorded.
    let mut g = day();
    g.difficulty = "hard".into();
    let case = 1;
    g.department = all_cases()[case]["department"].as_str().unwrap_or("psychiatry").into();
    g.mode = "endless".into();
    g.now = 1015;
    for n in 0..2 {
        g.spawn(case);
        let p = &mut g.patients[n];
        p.name = format!("handoff{n}");
        p.critical = false; p.needs_admission = true;
        p.status = "active".into(); p.slot = format!("wd-0{}",n+1);
        p.progression = 1e6; p.deterioration = 1e6;
    }
    let old_credit = FirstTreatmentCredit { score: 45, wrong_dx:false };
    g.patients[1].first_treatment_credit = Some(old_credit);
    g.patients[1].surgery_id = "burr_hole_drainage".into();
    g.patients[1].surgery_until = 1037;
    let duration = all_surgeries().iter().find(|s| s["id"]=="burr_hole_drainage").unwrap()["durationMin"].as_i64().unwrap() as i32;
    let remaining = g.minutes(10)-5;
    g.apply(&json!({"kind":"surgery","i":0,"choices":["burr_hole_drainage"]})).unwrap();
    assert_eq!(g.phase,"handoff");
    for action in [json!({"kind":"retry"}),json!({"kind":"next","department":"ent"}),json!({"kind":"start","department":"ent","mode":"endless","difficulty":"hard","level":1})] {
        let mut fresh = g.clone();
        fresh.apply(&action).unwrap();
        assert!(!fresh.patients.iter().any(|p| p.name.starts_with("handoff")));
    }
    // A mixed/loaded chart must not override the player's explicit decision
    // to switch department: carry is a shift transition, not a case-name filter.
    let mut switched = g.clone();
    switched.patients[0].case = all_cases().iter().position(|c| c["department"] == "ent").unwrap();
    switched.apply(&json!({"kind":"next", "department":"ent"})).unwrap();
    assert!(!switched.patients.iter().any(|p| p.name.starts_with("handoff")));
    g.apply(&json!({"kind":"next"})).unwrap();
    let a = g.patients.iter().position(|p| p.name=="handoff0").unwrap();
    let b = g.patients.iter().position(|p| p.name=="handoff1").unwrap();
    assert!(g.patients[a].surgery_preparing);
    assert!(g.patients[a].first_treatment_credit.is_none() && !g.patients[a].prior_success);
    assert_eq!(g.patients[b].first_treatment_credit.as_ref().unwrap().score,45);
    assert_ne!(g.patients[a].slot,g.patients[b].slot);
    let start = g.now;
    assert_eq!(g.patients[b].surgery_until,start+17);
    g.advance_to(start+remaining-1,doctor::Activity::Reconfirm,false);
    assert!(g.patients[a].surgery_preparing);
    g.advance_to(start+remaining,doctor::Activity::Reconfirm,false);
    assert!(!g.patients[a].surgery_preparing);
    assert_eq!(g.patients[a].surgery_until,start+remaining+duration);
    assert_eq!(g.stats.correct_treatments,0);
}
#[test]
fn smart_standby_waits_past_fifteen_for_final_report_not_intermediate() {
    let mut g = examining(90, &[("cbc", 3), ("tsh", 27)]);
    let mut second = g.patients[0].clone();
    second.critical = false;
    second.pending_exams = vec![PendingExam { id: "glu".into(), due_at: 509 }];
    g.patients.push(second);
    g.next_arrival = 508;
    g.apply(&json!({"kind":"standby_until_event"})).unwrap();
    assert_eq!(g.now, 507, "pause at the first completed patient batch");
    assert_eq!(g.patients[0].status, "active");
    assert_eq!(g.patients[0].countdown, 63);
    assert_eq!(g.patients[0].exams.len(), 2);
    assert_eq!(g.patients[1].status, "examining");
    assert_eq!(g.next_arrival, 508, "later arrival was not consumed");
    g.apply(&json!({"kind":"standby_until_event"})).unwrap();
    assert_eq!(g.now, 508);
    assert!(g.patients.len() > 2, "scheduled arrival interrupts smart wait");
    assert_eq!(g.patients[1].status, "examining");
    g.apply(&json!({"kind":"standby_until_event"})).unwrap();
    assert_eq!(g.now, 509);
    assert_eq!(g.patients[1].status, "active");
    assert_eq!(g.patients[0].countdown, 61);
}

#[test]
fn smart_standby_settles_all_same_minute_returns_and_death_still_wins() {
    let mut g = examining(7, &[("tsh", 7)]);
    let mut survivor = g.patients[0].clone();
    survivor.critical = false;
    survivor.countdown = 0;
    let mut another = survivor.clone();
    another.pending_exams[0].id = "cbc".into();
    g.patients.extend([survivor, another]);
    g.apply(&json!({"kind":"standby_until_event"})).unwrap();
    assert_eq!(g.now, 487);
    assert_eq!(g.patients[0].status, "deceased");
    assert!(g.patients[0].exams.is_empty());
    assert_eq!(g.patients[1].status, "active");
    assert_eq!(g.patients[2].status, "active");
    assert_eq!(g.stats.deaths, 1);
}

#[test]
fn smart_standby_ages_discharge_monitor_only_for_elapsed_minutes() {
    let mut g = examining(90, &[("tsh", 3)]);
    g.patients[0].critical = false;
    g.spawn(0);
    let p = &mut g.patients[1];
    p.status = "discharged".into();
    p.slot.clear();
    p.monitor = json!({"active":true,"dischargedAt":480,"windowMinutes":5,"shouldDeteriorate":false});
    g.apply(&json!({"kind":"standby_until_event"})).unwrap();
    assert_eq!(g.now, 483);
    assert_eq!(g.patients[1].monitor["elapsedMinutes"], 3);
    g.apply(&json!({"kind":"standby","minutes":15})).unwrap();
    assert_eq!(g.patients[1].monitor["elapsedMinutes"], 5);
}

#[test]
fn smart_standby_stops_on_actual_death_without_consuming_future_report() {
    let mut g = examining(3, &[("tsh", 7)]);
    let mut survivor = g.patients[0].clone();
    survivor.critical = false;
    survivor.pending_exams[0].due_at = 491;
    g.patients.push(survivor);
    g.apply(&json!({"kind":"standby_until_event"})).unwrap();
    assert_eq!(g.now, 483);
    assert_eq!(g.patients[0].status, "deceased");
    assert_eq!(g.patients[1].status, "examining");
    g.apply(&json!({"kind":"standby_until_event"})).unwrap();
    assert_eq!(g.now, 491);
    assert_eq!(g.patients[1].status, "active");
}

#[test]
fn smart_standby_full_beds_stops_at_report_and_at_actual_return() {
    let mut g = examining(90, &[("tsh", 3)]);
    g.patients[0].critical = false;
    g.patients[0].exam_from_ward = false;
    let mut filler = g.patients[0].clone();
    filler.pending_exams.clear();
    filler.status = "active".into();
    filler.stabilized = true;
    for i in 1..=g.outpatient_capacity() {
        filler.slot = format!("op-{i:02}");
        g.patients.push(filler.clone());
    }
    g.patients[1].critical = true;
    g.patients[1].stabilized = false;
    g.patients[1].countdown = 7;
    g.next_arrival = 488;
    g.apply(&json!({"kind":"standby_until_event"})).unwrap();
    assert_eq!(g.now, 483);
    assert_eq!(g.patients[0].status, "waiting");
    assert!(g.patients[0].exam_returning);
    assert!(g.patients[0].pending_exams.is_empty());
    g.apply(&json!({"kind":"standby_until_event"})).unwrap();
    assert_eq!(g.now, 487);
    assert_eq!(g.patients[0].status, "active");
    assert_eq!(g.next_arrival, 488);
}

#[test]
fn smart_standby_stops_on_critical_warning_before_deadline() {
    let mut g = day();
    g.spawn(1);
    g.patients[0].countdown = 25;
    g.next_arrival = 510;
    g.apply(&json!({"kind":"standby_until_event"})).unwrap();
    assert_eq!(g.now, 485);
    assert_eq!(g.patients[0].countdown, 20);
    assert_eq!(g.patients[0].status, "active");
    assert_eq!(g.next_arrival, 510);
}

#[test]
fn smart_standby_stops_on_arrival_even_without_exams() {
    let mut g = day();
    g.next_arrival = 517;
    g.apply(&json!({"kind":"standby_until_event"})).unwrap();
    assert_eq!(g.now, 517);
    assert_eq!(g.patients.len(), 1);
    assert!(g.next_arrival > 517);
}

#[test]
fn smart_standby_keeps_fixed_options_and_rescue_cap() {
    let mut g = examining(100, &[("tsh", 7)]);
    g.patients[0].critical = false;
    g.apply(&json!({"kind":"standby","minutes":30})).unwrap();
    assert_eq!(g.now, 510);
    assert_eq!(g.patients[0].status, "active");
    let mut g = day();
    g.now = g.end;
    g.overtime = true;
    g.spawn(1);
    g.patients[0].countdown = 200;
    g.apply(&json!({"kind":"standby_until_event"})).unwrap();
    assert_eq!(g.now, 1080);
    assert_eq!(g.patients[0].countdown, 140);
    assert_eq!(g.phase, "handoff");
}

#[test]
fn smart_standby_stops_at_surgery_or_ward_plan_completion() {
    let mut g = day();
    g.spawn(1);
    g.patients[0].countdown = 100;
    g.patients[0].surgery_until = 523;
    g.patients[0].surgery_id = "test_wrong_operation".into();
    g.apply(&json!({"kind":"standby_until_event"})).unwrap();
    assert_eq!(g.now, 523);
    assert_eq!(g.patients[0].surgery_until, 0);
    assert_eq!(g.stats.wrong_surgeries, 1);
    let mut g = day();
    let case = cases().iter().position(|c| c["wardPlan"].is_object()).unwrap();
    g.spawn(case);
    let p = &mut g.patients[0];
    p.slot = "wd-01".into();
    p.critical = false;
    p.ward_plan_due_at = 506;
    g.apply(&json!({"kind":"standby_until_event"})).unwrap();
    assert_eq!(g.now, 506);
    assert_eq!(g.patients[0].ward_plan_due_at, 0);
    assert!(g.patients[0].ward_plan_result.is_object());
}

#[test]
fn smart_standby_handles_exam_overtime_and_no_actionable_event() {
    let mut g = examining(90, &[("tsh", 25)]);
    g.patients[0].critical = false;
    g.end = g.now;
    g.exam_overtime = true;
    g.patients[0].exam_followthrough = true;
    g.apply(&json!({"kind":"standby_until_event"})).unwrap();
    assert_eq!(g.now, 505);
    assert_eq!(g.patients[0].status, "active");
    assert!(g.exam_overtime);
    assert!(g.apply(&json!({"kind":"standby_until_event"})).is_err());
    assert_eq!(g.now, 505);
}

#[test]
fn timeline_critical_transition_only_spends_time_after_minute_25() {
    let mut long = Game {
        difficulty: "hell".into(),
        ..day()
    };
    long.spawn(45);
    long.patients[0].progression = 50.; // hell: two progression units per actual minute
    let mut split = long.clone();
    long.advance(30, true); // 40 actual minutes
    split.advance(15, true);
    split.advance(15, true); // 20 + 20 actual minutes
    for g in [&long, &split] {
        let p = &g.patients[0];
        assert_eq!(
            (g.now, p.status.as_str(), p.critical, p.countdown),
            (520, "active", true, 25)
        );
        let conversion = g
            .notice_log
            .iter()
            .find(|n| n.text.contains("转为危重"))
            .unwrap();
        assert_eq!(conversion.at, 505);
    }
}

#[test]
fn timeline_dead_before_result_gets_no_report_or_reward() {
    let mut g = examining(5, &[("tsh", 20)]);
    let balance = g.coins;
    g.advance(20, true);
    let p = &g.patients[0];
    assert_eq!((p.status.as_str(), g.stats.deaths), ("deceased", 1));
    assert!(p.exams.is_empty() && p.pending_exams.is_empty());
    assert_eq!(g.coins, balance);
}

#[test]
fn timeline_expiry_wins_a_tie_with_the_final_report() {
    let mut g = examining(5, &[("tsh", 5)]);
    g.advance(20, true);
    let p = &g.patients[0];
    assert!(p.exams.is_empty());
    assert_eq!((p.status.as_str(), g.stats.deaths), ("deceased", 1));
    assert!(!g.notice_log.iter().any(|n| n.kind == "lab"));
}

#[test]
fn timeline_alive_exam_return_keeps_remaining_countdown() {
    let mut g = examining(25, &[("tsh", 15)]);
    g.advance(20, true);
    let p = &g.patients[0];
    assert_eq!(
        (p.status.as_str(), p.countdown, g.stats.deaths),
        ("active", 5, 0)
    );
    assert_eq!(p.exams[0]["completedAt"], 495);
}

#[test]
fn timeline_critical_patient_dies_while_waiting_for_bed_after_exam_return() {
    let mut g = examining(5, &[("tsh", 2)]);
    g.patients[0].exam_from_ward = true;
    // Occupy every ward bed so the returned patient cannot resume care.
    for n in 1..=6 {
        let mut blocker = g.patients[0].clone();
        blocker.name = format!("占床患者{n}");
        blocker.status = "active".into();
        blocker.slot = format!("wd-{n:02}");
        blocker.critical = false;
        blocker.stabilized = true;
        blocker.countdown = 0;
        blocker.pending_exams.clear();
        g.patients.push(blocker);
    }
    g.advance(10, true);
    let p = &g.patients[0];
    assert_eq!(p.status, "deceased");
    assert_eq!(p.countdown, 0);
    assert!(p.exams.iter().any(|exam| exam["id"] == "tsh"));
    assert_eq!(g.stats.deaths, 1);
}

#[test]
fn timeline_simultaneous_reports_before_expiry_only() {
    let mut g = examining(10, &[("cbc", 5), ("ecg", 5), ("tsh", 12)]);
    g.advance(15, false);
    let p = &g.patients[0];
    let results: Vec<_> = p
        .exams
        .iter()
        .map(|e| {
            (
                e["id"].as_str().unwrap(),
                e["completedAt"].as_i64().unwrap(),
            )
        })
        .collect();
    assert_eq!(results, [("cbc", 485), ("ecg", 485)]);
    assert_eq!((p.status.as_str(), g.stats.deaths), ("deceased", 1));
}

#[test]
fn timeline_surgery_pauses_countdown_until_completion() {
    let mut g = day();
    g.spawn(1);
    let p = &mut g.patients[0];
    p.countdown = 40;
    p.surgery_until = 495;
    p.surgery_id = "test_wrong_operation".into();
    g.advance(20, false);
    let p = &g.patients[0];
    // Failed surgery takes 15 off 40; only five postoperative minutes have elapsed.
    assert_eq!(p.countdown, 20);
    assert_eq!(p.surgery_history[0]["completedAt"], "08:15");
    assert_eq!(g.stats.wrong_surgeries, 1);
}

#[test]
fn timeline_overdue_report_resumes_at_current_time_not_in_the_past() {
    let mut g = examining(25, &[("tsh", -5)]);
    g.advance(5, true);
    assert_eq!(g.patients[0].countdown, 20);
    assert_eq!(g.patients[0].spawn, 480);
    assert!(g.notice_log.iter().all(|n| n.at >= 480));
}

#[test]
fn timeline_finished_exam_before_handoff_is_not_pending_at_handoff() {
    let mut long = examining(90, &[("tsh", 5)]);
    long.patients[0].critical = false;
    long.patients[0].prevented = true;
    long.end = 500;
    long.next_arrival = long.end + 5;
    let mut split = long.clone();
    long.advance(20, true);
    split.advance(10, true);
    split.advance(10, true);
    for g in [&long, &split] {
        assert_eq!(
            (g.now, g.phase.as_str(), g.exam_overtime),
            (500, "handoff", false)
        );
        assert_eq!(g.patients.len(), 1);
    }
}

#[test]
fn timeline_monitor_releases_scheduled_followup_at_its_expiry() {
    let mut long = day();
    long.spawn(0);
    let p = &mut long.patients[0];
    p.status = "discharged".into();
    p.slot.clear();
    p.severity = 5;
    p.followup = 482;
    p.monitor = json!({"active":true, "dischargedAt":480, "windowMinutes":5,
                       "shouldDeteriorate":false});
    let mut split = long.clone();
    long.advance(15, false);
    split.advance(5, false);
    split.advance(10, false);
    for g in [&long, &split] {
        assert_eq!(g.patients.len(), 2);
        let visit = &g.patients[1];
        assert_eq!((visit.spawn, visit.countdown), (485, 60));
        assert_eq!(g.patients[0].monitor["elapsedMinutes"], 5);
    }
}

#[test]
fn timeline_monitor_window_keeps_absolute_discharge_deadline_across_actions() {
    let mut g = day();
    g.spawn(0);
    g.now = 485;
    let p = &mut g.patients[0];
    p.status = "discharged".into();
    p.slot.clear();
    p.severity = 5;
    p.followup = 482;
    p.monitor = json!({"active":true, "dischargedAt":480, "windowMinutes":5,
                       "elapsedMinutes":0, "shouldDeteriorate":false});
    g.advance(1, false);
    // A one-minute request is rounded to the engine's five-minute action
    // unit. The monitor expires at its absolute deadline (485), and the
    // overdue follow-up is released at that event boundary, not at 490.
    assert_eq!(g.now, 490);
    assert_eq!(g.patients[0].monitor["elapsedMinutes"], 5);
    assert_eq!(g.patients[0].monitor["active"], false);
    assert_eq!(g.patients.len(), 2);
    assert_eq!(g.patients[1].spawn, 485);
}

#[test]
fn smart_wait_does_not_extend_an_already_elapsed_monitor_window() {
    let mut g = day();
    g.spawn(0);
    g.now = 485;
    let p = &mut g.patients[0];
    p.status = "discharged".into();
    p.slot.clear();
    p.severity = 5;
    p.followup = 482;
    p.monitor = json!({"active":true, "dischargedAt":480, "windowMinutes":5,
                       "elapsedMinutes":0, "shouldDeteriorate":false});
    g.standby_until_event().unwrap();
    assert_eq!(g.now, 485);
    assert_eq!(g.patients[0].monitor["elapsedMinutes"], 5);
    assert_eq!(g.patients[0].monitor["active"], false);
    assert_eq!(g.patients.len(), 2);
    assert_eq!(g.patients[1].spawn, 485);
}

#[test]
fn timeline_expiry_cancels_inflight_ward_plan_without_scoring() {
    let mut g = day();
    let case = cases()
        .iter()
        .position(|c| c["wardPlan"].is_object())
        .unwrap();
    g.spawn(case);
    let p = &mut g.patients[0];
    p.slot = "wd-01".into();
    p.critical = true;
    p.countdown = 5;
    p.ward_plan_due_at = 490;
    g.advance(10, false);
    let p = &g.patients[0];
    assert_eq!(p.status, "deceased");
    assert!(p.ward_plan_result.is_null());
    assert_eq!(p.ward_plan_due_at, 0);
}

#[test]
fn timeline_no_elapsed_time_at_shift_boundary_grants_no_free_rest() {
    let mut g = examining(25, &[("tsh", 5)]);
    g.end = g.now;
    let before = serde_json::to_value(&g.doctor).unwrap();
    g.advance(15, true);
    assert_eq!(g.now, 480);
    assert_eq!(g.patients[0].countdown, 25);
    assert!(g.exam_overtime);
    assert_eq!(serde_json::to_value(&g.doctor).unwrap(), before);
}

#[test]
fn timeline_specialty_checkpoint_occurs_once_at_scheduled_minute() {
    let mut long = Game {
        department: "cardiology".into(),
        difficulty: "hell".into(),
        now: 680,
        ..day()
    };
    let mut split = long.clone();
    long.advance(30, false);
    split.advance(15, false);
    split.advance(15, false);
    for g in [&long, &split] {
        assert_eq!(g.patients.len(), 1);
        let p = &g.patients[0];
        let start = g.critical_windows().for_case(p.data());
        assert_eq!((g.now, p.spawn, p.countdown), (720, 696, start - 24));
    }
}

#[test]
fn timeline_failed_work_charges_only_elapsed_units_across_reports() {
    for (level, until_death) in [(1, 1), (1, 7), (2, 10), (2, 14)] {
        let mut g = Game {
            difficulty: "hell".into(),
            level,
            ..day()
        };
        g.spawn(1);
        g.patients[0].countdown = until_death;
        g.stats.deaths = 1;
        g.spawn(0);
        g.patients[1].status = "examining".into();
        g.patients[1].slot.clear();
        g.patients[1].pending_exams = vec![
            PendingExam {
                id: "tsh".into(),
                due_at: 484,
            },
            PendingExam {
                id: "glu".into(),
                due_at: 488,
            },
        ];
        g.advance(15, false);
        let d = serde_json::to_value(&g.doctor).unwrap();
        let work = until_death / 5;
        let fatigue = if level == 2 { until_death / 10 } else { 0 };
        assert_eq!((g.now, g.phase.as_str()), (480 + until_death, "fail"));
        assert_eq!(d["stress"], 10 + work + fatigue);
        assert_eq!(d["energy"], 100 - work - fatigue);
        assert_eq!(d["focus"], 90 - work);
    }
}

#[test]
fn timeline_failed_diagnosis_still_has_its_single_immediate_effect() {
    let mut g = day();
    g.spawn(1);
    g.stats.deaths = 1;
    g.patients[0].countdown = 1;
    g.advance_for(5, doctor::Activity::Diagnosis { correct: true });
    let d = serde_json::to_value(&g.doctor).unwrap();
    assert_eq!((g.now, g.phase.as_str()), (481, "fail"));
    assert_eq!(d["stress"], 8);
    assert_eq!(d["energy"], 100);
    assert_eq!(d["focus"], 92);
    assert_eq!(d["morale"], 77);
}

#[test]
fn timeline_overdue_report_batches_return_in_original_due_order() {
    let mut g = day();
    for _ in 0..8 {
        g.spawn(0); // leave one free room
        g.patients.last_mut().unwrap().prevented = true;
    }
    for orders in [vec![("tsh", 470), ("glu", 479)], vec![("cbc", 475)]] {
        g.spawn(0);
        let p = g.patients.last_mut().unwrap();
        p.status = "examining".into();
        p.slot.clear();
        p.pending_exams = orders
            .into_iter()
            .map(|(id, due_at)| PendingExam {
                id: id.into(),
                due_at,
            })
            .collect();
    }
    g.advance(5, true);
    let a = &g.patients[8];
    let b = &g.patients[9];
    assert_eq!(
        (a.status.as_str(), b.status.as_str()),
        ("waiting", "active")
    );
    assert_eq!(a.exams.len(), 2);
    assert_eq!(b.exams.len(), 1);
    assert!(g.notice_log.iter().all(|notice| notice.at >= 480));
    assert_eq!(b.spawn, 480);
}

#[test]
fn timeline_standby_closing_allows_due_arrival_and_followup_only_before_handoff() {
    for offset in [-1, 0] {
        let mut g = day();
        g.spawn(1);
        g.patients[0].countdown = 70;
        g.spawn(0);
        g.patients[1].status = "discharged".into();
        g.patients[1].slot.clear();
        g.end = 490;
        g.next_arrival = g.end + offset;
        g.patients[1].followup = g.end + offset;
        g.advance(15, true);
        assert!(g.overtime);
        assert_eq!(g.now, 490);
        assert_eq!(g.patients.len(), if offset < 0 { 4 } else { 2 });
    }
}

#[test]
fn score_includes_load_surgery_and_return_penalties() {
    let mut g = day();
    g.spawn(0); // 首例复杂度 -24，日班容量 15（占用率 1/15）。
    g.stats = Stats {
        correct_diagnoses: 1,
        correct_treatments: 1,
        stabilized: 1,
        consults: 1,
        wrong_diagnoses: 1,
        wrong_treatments: 1,
        deaths: 1,
        left: 1,
        unstable_discharges: 1,
        harmful: 1,
        extras: 1,
        completeness_score: 40,
        completeness_rating: 8,
        unstable_prognosis: 1,
        returns: 1,
        successful_surgeries: 1,
        wrong_surgeries: 1,
        redundant_surgeries: 1,
        ..Stats::default()
    };
    g.refresh_rating();
    assert_eq!((g.rating, g.score, g.stars), (75, 725, 2));
    g.used_hints = true;
    g.difficulty = "easy".into();
    g.finish(true);
    assert_eq!((g.score, g.stars, g.unlocked), (464, 1, 1));
}

#[test]
fn discharging_mild_patient_with_good_score_never_lowers_rating() {
    let mut g = day();
    g.spawn(0); // 轻症（焦虑）
    let mild_idx = 0;
    let severe_idx = 1;
    // 放入一名高复杂度重症患者，模拟原先“均值负荷倒挂”场景。
    g.spawn(1);
    g.patients[mild_idx].complexity = 0;
    g.patients[severe_idx].complexity = -60;
    g.refresh_rating();

    // 给轻症患者完成查体、检查、正确诊断与有效治疗后出院。
    g.apply(&serde_json::json!({"kind":"physical","i":mild_idx}))
        .unwrap();
    g.apply(&serde_json::json!({"kind":"exam","i":mild_idx,"choices":["ecg"]}))
        .unwrap();
    g.advance(60, true);
    g.apply(&serde_json::json!({"kind":"diagnosis","i":mild_idx,"choices":["anxiety"]}))
        .unwrap();
    g.apply(
        &serde_json::json!({"kind":"drug","i":mild_idx,"choices":["sertraline","lorazepam"]}),
    )
    .unwrap();
    g.apply(&serde_json::json!({"kind":"device","i":mild_idx,"choices":["bp_monitor"]}))
        .unwrap();
    let before = g.rating;
    g.apply(&serde_json::json!({"kind":"discharge","i":mild_idx}))
        .unwrap();
    let receipt = &g.patients[mild_idx].report["receipt"];
    let total = g.patients[mild_idx].report["totalScore"].as_i64().unwrap();
    assert!(total >= 75, "expected good score, got {total}");
    assert!(
        receipt["loadDelta"].as_i64().unwrap() >= 0,
        "discharging mild patient should not worsen load: {receipt}"
    );
    assert!(
        receipt["ratingNet"].as_i64().unwrap() > 0 && g.rating > before,
        "good discharge should increase shift rating: before={before}, after={}, receipt={receipt}",
        g.rating
    );
}

#[test]
fn rating_has_no_overflow_buffer_above_hundred_or_below_minus_hundred() {
    let mut g = day();
    g.stats.completeness_rating = 40;
    g.refresh_rating();
    assert_eq!(g.rating, 100);
    assert_eq!(g.raw_rating(), 100);
    // 扣 10 分后应立刻掉到 90，而不是停留在 100。
    g.stats.completeness_rating -= 10;
    g.refresh_rating();
    assert_eq!(g.rating, 90);

    // 下限同样不保留负向溢出缓冲。
    g.stats.completeness_rating -= 300;
    g.refresh_rating();
    assert_eq!(g.rating, -100);
    assert_eq!(g.raw_rating(), -100);
    g.stats.completeness_rating += 8;
    g.refresh_rating();
    assert_eq!(g.rating, -92);
}

#[test]
fn discharge_receipt_includes_same_minute_bed_assignment() {
    for level in [1, 2] {
        for kind in ["none", "ordinary", "exam", "referral", "critical", "exam_overtime"] {
            let mut g = day();
            g.level = level;
            g.unlocked = level;
            g.difficulty = "easy".into();
            g.critical_enabled = false;
            g.now = if level == 1 { 480 } else { 1020 };
            g.end = if level == 1 { 1020 } else { 1920 };
            g.next_arrival = 0;
            g.spawn(0);
            // Populate the real outpatient capacity with quiet, distinct occupants.
            let template = g.patients[0].clone();
            for bed in 2..=g.outpatient_capacity() {
                let mut p = template.clone();
                p.slot = format!("op-{bed:02}");
                g.patients.push(p);
            }
            let target_slot = g.patients[0].slot.clone();
            if kind != "none" {
                let mut p = template.clone();
                p.status = "waiting".into();
                p.slot.clear();
                p.complexity = -60;
                if kind == "critical" {
                    g.difficulty = "hard".into();
                    g.critical_enabled = true;
                    p.critical = true;
                    p.unstable = true;
                    p.countdown = 21;
                }
                p.exam_returning = matches!(kind, "exam" | "exam_overtime");
                p.referral_returning = kind == "referral";
                p.exam_batch_done = if p.exam_returning { vec!["tsh".into()] } else { vec![] };
                if kind == "exam_overtime" {
                    g.now = g.end;
                    g.exam_overtime = true;
                    p.exam_followthrough = true;
                    g.patients[0].exam_followthrough = true;
                }
                g.patients.push(p);
            }
            g.refresh_rating();
            let (before, score_before, now) = (g.rating, g.score, g.now);
            g.apply(&json!({"kind":"discharge","i":0})).unwrap();
            assert_eq!(g.now, now);
            assert_eq!(g.patients[0].status, "discharged");
            if kind != "none" { assert_eq!(g.patients.last().unwrap().slot, target_slot); }
            if kind == "critical" { assert_eq!(g.patients.last().unwrap().countdown, 21); }
            let report = &g.patients[0].report;
            let r = &report["receipt"];
            assert_eq!(r["ratingBefore"], before, "{level}/{kind}");
            assert_eq!(r["scoreBefore"], score_before, "{level}/{kind}");
            assert_eq!(r["ratingAfter"], g.rating, "{level}/{kind}");
            assert_eq!(r["scoreAfter"], g.score, "{level}/{kind}");
            assert_eq!(r["ratingNet"], g.rating-before, "{level}/{kind}");
            assert_eq!(r["scoreNet"], g.score-score_before, "{level}/{kind}");
            let points = |v: &V| v.as_i64().unwrap() as i32;
            assert_eq!(points(&r["loadDelta"]) + points(&report["ratingDelta"]) - points(&r["previousRating"]) + points(&r["adjustment"]), g.rating-before);
            let suffix = format!("当班净变化 {:+} · 总分 {:+}", g.rating-before, g.score-score_before);
            let notice = g.notice_log.iter().find(|n| n.kind == "followup" && n.patient == Some(0)).unwrap();
            assert!(notice.text.ends_with(&suffix), "{level}/{kind}: {}", notice.text);
            if kind != "none" {
                let arrival = g.notice_log.iter().rev().find(|n| n.patient == Some(g.patients.len()-1)).unwrap();
                assert!(arrival.id > notice.id, "discharge notice precedes new/returning bed assignment");
            }
            assert!(g.notices.iter().any(|n| n.ends_with(&suffix)));
            let restored = Game::load(&serde_json::to_string(&g).unwrap()).unwrap();
            assert_eq!(restored.patients[0].report, *report);
        }
    }
}

#[test]
fn discharge_receipt_final_action_includes_last_followthrough_handoff() {
    let mut g = day();
    g.difficulty = "easy".into();
    g.critical_enabled = false;
    g.spawn(0);
    g.now = g.end + 10;
    g.exam_overtime = true;
    g.patients[0].exam_followthrough = true;
    g.next_arrival = 0;
    g.refresh_rating();
    g.apply(&json!({"kind":"discharge","i":0})).unwrap();
    assert_eq!((g.now, g.phase.as_str()), (1030, "handoff"));
    let r = &g.patients[0].report["receipt"];
    assert_eq!(r["scoreAfter"], g.score);
    assert_eq!(r["ratingAfter"], g.rating);
    assert_eq!(g.stats.finished, 1);
}

#[test]
fn expedited_bed_release_receipt_stays_with_discharged_patient() {
    let mut g = day();
    g.difficulty = "easy".into();
    g.critical_enabled = false;
    g.next_arrival = 0;
    g.spawn(0);
    let template = g.patients[0].clone();
    for bed in 1..=6 {
        let mut p = template.clone();
        p.slot = format!("wd-{bed:02}");
        p.admitted = true;
        // Avoid a randomized deterioration return during expedited
        // admission's 15-minute action; this test isolates receipt scope.
        p.correct = Some(true);
        p.diagnosis = p.data()["correctDiagnosisId"].as_str().unwrap().into();
        p.outcome = "improved".into();
        p.stabilized = true;
        p.unstable = false;
        g.patients.push(p);
    }
    g.refresh_rating();
    let mut discharge_only = g.clone();
    discharge_only.apply(&json!({"kind":"discharge","i":1})).unwrap();
    let expected = discharge_only.patients[1].report["receipt"].clone();
    g.apply(&json!({"kind":"expedite","i":0,"choices":["1"]})).unwrap();
    assert_eq!(g.patients[0].slot, "wd-01");
    assert_eq!(g.patients[1].status, "discharged");
    assert!(g.now > discharge_only.now);
    assert_eq!(g.patients[1].report["receipt"], expected);
}

#[test]
fn opening_score_keeps_displayed_rating_for_handoff_and_receipt() {
    let mut g = day();
    g.spawn(0);
    let mut handoff = g.clone();
    handoff.finish(true);
    assert_eq!((handoff.rating, handoff.score), (100, 1100));
    g.clinical(0, "discharge", vec![]).unwrap();
    assert_eq!(g.patients[0].report["receipt"]["scoreBefore"], 1100);
}

#[test]
fn historical_handoff_preserves_cancelled_exams_across_restore_and_retry() {
    for level in [1,2] {
        let mut g = day();
        g.mode = "endless".into();
        g.level = level;
        g.critical_enabled = false;
        g.now = if level == 1 { 480 } else { 1020 };
        g.end = if level == 1 { 1020 } else { 1920 };
        g.next_arrival = 0;
        g.spawn(0);
        g.apply(&json!({"kind":"exam","i":0,"choices":["tsh"]})).unwrap();
        assert_eq!(g.patients[0].status, "examining");
        assert!(!g.patients[0].pending_exams.is_empty());
        let clock = g.now;
        g.apply(&json!({"kind":"finish"})).unwrap();
        assert_eq!((g.phase.as_str(),g.now,g.early),("handoff",clock,true));
        let p = &g.patients[0];
        assert_eq!(p.status,"examining");
        assert!(p.slot.is_empty() && p.pending_exams.is_empty() && !p.exam_returning && p.exams.is_empty());
        let saved = serde_json::to_value(p).unwrap();
        let mut restored = Game::load(&serde_json::to_string(&g).unwrap()).unwrap();
        assert_eq!(serde_json::to_value(&restored.patients[0]).unwrap(),saved);
        assert_eq!((restored.score,restored.rating,restored.now),(g.score,g.rating,g.now));
        assert!(restored.apply(&json!({"kind":"next"})).is_err(),"early finish is not a valid advance");
        restored.apply(&json!({"kind":"retry"})).unwrap();
        assert_eq!((restored.phase.as_str(),restored.level),("game",level));
        assert!(restored.patients.iter().all(|p| !p.carried && !p.exam_returning && p.pending_exams.is_empty()));
    }
}

#[test]
fn empty_exam_queue_is_repaired_only_for_the_live_simulation() {
    let mut live = day();
    live.critical_enabled = false;
    live.spawn(0);
    let patient = &mut live.patients[0];
    patient.status = "examining".into();
    patient.slot.clear();
    patient.pending_exams.clear();
    for phase in ["game","handoff","fail"] {
        let mut g = live.clone();
        g.phase = phase.into();
        let restored = Game::load(&serde_json::to_string(&g).unwrap()).unwrap();
        let p = &restored.patients[0];
        assert_eq!((p.status.as_str(),p.exam_returning),if phase == "game" {("waiting",true)} else {("examining",false)},"phase={phase}");
        assert!(p.pending_exams.is_empty() && p.exams.is_empty());
    }
}

#[test]
fn ordinary_exam_followthrough_finishes_and_next_shift_does_not_carry_it() {
    let mut g = day();
    g.mode = "endless".into();
    g.critical_enabled = false;
    g.difficulty = "easy".into();
    g.now = g.end - 1;
    g.next_arrival = 0;
    g.spawn(0);
    g.apply(&json!({"kind":"exam","i":0,"choices":["tsh"]})).unwrap();
    assert_eq!(g.patients[0].status,"examining");
    let due = g.patients[0].pending_exams[0].due_at;
    g.apply(&json!({"kind":"standby_until_event"})).unwrap();
    assert_eq!((g.phase.as_str(), g.now), ("game", g.end));
    assert!(g.exam_overtime);
    g.apply(&json!({"kind":"standby_until_event"})).unwrap();
    assert_eq!((g.phase.as_str(),g.patients[0].status.as_str(),g.now),("game","active",due));
    assert!(g.patients[0].exams.iter().any(|e| e["id"]=="tsh"));
    g.apply(&json!({"kind":"discharge","i":0})).unwrap();
    assert_eq!(g.phase,"handoff");
    assert!(!g.early);
    let mut reload = Game::load(&serde_json::to_string(&g).unwrap()).unwrap();
    assert_eq!(serde_json::to_value(&reload.patients[0]).unwrap(),serde_json::to_value(&g.patients[0]).unwrap());
    reload.apply(&json!({"kind":"next","department":"psychiatry"})).unwrap();
    assert_eq!(reload.level,2);
    assert!(reload.patients.iter().all(|p| !p.carried && !p.exam_returning && p.pending_exams.is_empty()));
}

#[test]
fn early_handoff_does_not_record_progress() {
    let mut g = day();
    g.finish(true);
    assert_eq!((g.stars, g.progress[0], g.unlocked), (0, 0, 1));
    g.phase = "game".into();
    g.now = 1015;
    g.advance(15, true);
    assert_eq!(g.phase, "handoff");
    assert_eq!((g.now, g.progress[0], g.unlocked), (1020, 0, 2));
}

#[test]
fn campaign_eighth_opens_with_huang_without_forcing_endless_or_extra_arrivals() {
    let huang = cases()
        .iter()
        .position(|c| c["id"] == "psy_acute_toxic_delirium_huang")
        .unwrap();
    let mut g = Game {
        unlocked: 8,
        ..Game::default()
    };
    for difficulty in ["easy", "normal", "hard", "hell"] {
        let start = json!({"kind":"start","mode":"campaign","department":"psychiatry","difficulty":difficulty,"level":8});
        g.apply(&start).unwrap();
        assert_eq!(
            (
                g.patients[0].case,
                g.patients[0].name.as_str(),
                g.patients[0].spawn
            ),
            (huang, "黄春风", 1020)
        );
        assert_eq!(g.patients.len(), 3);
        assert_eq!(g.patients.iter().filter(|p| p.case == huang).count(), 1);
        assert_eq!(g.patients[0].critical, g.critical_enabled);
    }
    for (mode, level) in [("endless", 8), ("campaign", 7)] {
        g.apply(&json!({"kind":"start","mode":mode,"department":"psychiatry","difficulty":"easy","level":level})).unwrap();
        assert!(g.patients.iter().all(|p| p.case != huang));
    }
}

#[test]
fn enlarged_pool_cannot_raise_normal_critical_draw_probability() {
    let expanded: Vec<_> = (0..cases().len()).collect();
    for night in [false, true] {
        let (reference_critical, reference_ordinary) = arrival_totals(
            cases().iter().filter(|c| c["expansionCategory"].is_null()),
            night,
        );
        let (critical, ordinary) = arrival_totals(cases().iter(), night);
        let scaled = critical * normal_critical_scale(&expanded, night);
        assert!(
            scaled / (scaled + ordinary)
                <= reference_critical / (reference_critical + reference_ordinary) + 1e-10
        );
    }
}

#[test]
fn normal_no_forced_critical_on_last_night() {
    let mut g = Game {
        level: 8,
        unlocked: 8,
        ..day()
    };
    g.start_shift();
    assert_eq!((g.now, g.end, g.patients.len()), (1020, 1920, 3));
    assert!(g.patients.iter().filter(|p| p.critical).count() <= 1);
    g.next_arrival = 0;
    g.now = 1375;
    g.advance(10, false);
    assert_eq!(g.patients.len(), 3);
}

#[test]
fn sequential_critical_deaths_fail_even_at_handoff() {
    let mut g = day();
    g.now = g.end - 10;
    for i in [1, 4] {
        g.spawn(i);
        g.patients.last_mut().unwrap().countdown = 5;
        g.advance(5, true);
    }
    assert_eq!(g.phase, "fail");
    assert_eq!((g.stats.deaths, g.unlocked), (2, 1));
}

#[test]
fn last_patient_discharge_or_death_finishes_overtime_normally() {
    for discharge in [true, false] {
        let mut g = day();
        g.now = g.end - 5;
        g.spawn(1);
        g.advance(5, false);
        assert!(g.overtime);
        if discharge {
            g.clinical(0, "discharge", vec![]).unwrap();
        } else {
            g.patients[0].countdown = 5;
            g.advance(5, false);
        }
        assert_eq!(g.phase, "handoff");
        assert!(!g.early);
        assert_eq!(g.unlocked, 2);
    }
}

#[test]
fn normal_overtime_caps_and_penalizes_unstable_patient() {
    let mut g = day();
    g.now = g.end - 5;
    g.spawn(1);
    g.patients[0].complexity = -92;
    g.patients[0].deterioration = 500.;
    g.advance(15, false);
    assert!(g.overtime);
    g.advance(50, false);
    let mut extended = g.clone();
    extended.exam_overtime = true;
    extended.patients[0].exam_followthrough = true;
    extended.advance(15, false);
    assert_eq!(extended.phase, "game");
    assert_eq!((extended.rating, extended.score), (83, 1083));
    assert_eq!(g.now, 1070);
    g.advance(15, false);
    assert_eq!(g.phase, "handoff");
    assert_eq!((g.now, g.stats.unstable_prognosis), (1080, 1));
    assert_eq!(g.rating, 83);
    assert_eq!(g.score, 1000 + g.rating);
}

#[test]
fn monitor_return_keeps_record_and_cancels_duplicate_visit() {
    let mut g = day();
    g.spawn(0);
    let p = &mut g.patients[0];
    p.status = "discharged".into();
    p.slot.clear();
    p.physical = true;
    p.report = json!({"totalScore":50});
    p.followup = 485;
    p.monitor = json!({"active":true,"dischargedAt":480,"windowMinutes":5,
        "baselineComplexity":-24,"currentComplexity":-24,
        "baselineSeverityTier":1,"currentSeverityTier":1,
        "shouldDeteriorate":true,"deteriorationRatePerMin":4,
        "returnProbability":0.5,"returnRoll":0.0});
    g.advance(5, false);
    g.advance(10, false);
    assert_eq!((g.patients.len(), g.stats.returns), (1, 1));
    let p = &g.patients[0];
    assert_eq!(p.status, "active");
    assert!(p.physical && p.report["totalScore"] == 50);
    assert_eq!(p.complexity, -44);
    assert_eq!((p.visit, p.spawn), (480, 485));
}

#[test]
fn returning_patient_joins_queue_behind_existing_waiters() {
    let mut g = day();
    g.spawn(0);
    let p = &mut g.patients[0];
    p.status = "discharged".into();
    p.slot.clear();
    p.followup = 485;
    p.monitor = json!({"active":true,"dischargedAt":480,"windowMinutes":5,
        "baselineComplexity":-24,"currentComplexity":-24,
        "baselineSeverityTier":1,"currentSeverityTier":1,
        "shouldDeteriorate":true,"deteriorationRatePerMin":4,
        "returnProbability":0.5,"returnRoll":0.0});
    for _ in 0..10 {
        g.spawn(0)
    }
    g.advance(5, false);
    assert_eq!(g.patients.len(), 11);
    assert_eq!(g.patients[0].status, "waiting");
    assert_eq!(g.patients[10].status, "waiting");
    let mut g = Game::load(&serde_json::to_string(&g).unwrap()).unwrap();
    g.patients[1].status = "left".into();
    g.advance(5, false);
    assert_eq!(g.patients[10].slot, "op-01");
    assert_eq!(g.patients[0].status, "waiting");
    g.patients[2].status = "left".into();
    g.advance(5, false);
    assert_eq!(g.patients[0].slot, "op-02");
    assert_eq!((g.patients.len(), g.stats.returns), (11, 1));
}

#[test]
fn followup_waits_for_monitor_expiration() {
    let mut g = day();
    g.spawn(0);
    let p = &mut g.patients[0];
    p.status = "discharged".into();
    p.slot.clear();
    p.followup = 482;
    p.monitor =
        json!({"active":true,"dischargedAt":480,"windowMinutes":5,"shouldDeteriorate":false});
    g.advance(15, false);
    g.advance(15, false);
    assert_eq!(g.patients.len(), 2);
    assert_eq!((g.patients[1].visit, g.patients[1].spawn), (485, 485));
    assert_eq!(g.stats.returns, 0);
}

#[test]
fn ward_only_queue_and_observation_fallback() {
    // 白班门诊 9 位：新患者（含危重/需住院）一律先入门诊，满员候诊不溢出病房。
    let mut g = day();
    for _ in 0..10 {
        g.spawn(1);
    }
    assert_eq!(g.patients[8].slot, "op-09");
    assert_eq!(g.patients[9].status, "waiting");
    assert!(g.free_slot(false, false).is_none());
    assert_eq!(g.free_slot(true, false).as_deref(), Some("wd-01"));
    g.advance(15, false);
    assert_eq!((g.patients[9].wait, g.patients[9].countdown), (15, 0));
    g.patients[2].status = "left".into();
    g.assign_waiting();
    assert_eq!(g.patients[9].slot, "op-03");
    // 夜班急诊留观 4 位：同样先入留观，满员候诊不溢出病房。
    let mut g = Game {
        level: 2,
        now: 1020,
        end: 1920,
        ..day()
    };
    for _ in 0..5 {
        g.spawn(0);
    }
    assert_eq!(g.patients[3].slot, "op-04");
    assert_eq!(g.patients[4].status, "waiting");
    assert!(g.free_slot(false, false).is_none());
    assert_eq!(g.free_slot(true, false).as_deref(), Some("wd-01"));
}

#[test]
fn lunch_and_no_repeated_regular_arrivals() {
    let mut g = day();
    g.now = 690;
    g.schedule_arrival();
    assert_eq!(g.next_arrival, 810);
    g.now = 805;
    g.advance(15, true);
    assert_eq!(g.patients[0].spawn, 810);
    assert!((850..=880).contains(&g.next_arrival));
    for _ in 1..cases().len() {
        g.arrival()
    }
    g.arrival();
    let noncritical = cases().iter().filter(|c| c["critical"] != true).count();
    assert_eq!(g.patients.len(), noncritical + 1);
    assert!(g.patients.iter().all(|p| p.variant == 0));
}

#[test]
fn mistakes_accelerate_progression_and_prevention_blocks_it() {
    let mut g = day();
    // 病例 45 的恶化间隔为 45，转危重阈值为 36。误诊和治疗失误叠加为两倍。
    for _ in 0..3 {
        g.spawn(45)
    }
    g.patients[0].correct = Some(false);
    g.patients[0].outcome = "worsened".into();
    g.patients[2].prevented = true;
    g.advance(20, false);
    assert!(g.patients[0].critical);
    assert_eq!(g.patients[0].countdown, 68); // 18 minutes to convert, two in critical care
    assert!(!g.patients[1].critical);
    g.advance(20, false);
    assert!(!g.patients[1].critical);
    g.patients[0].status = "discharged".into();
    g.advance(40, false);
    assert!(g.patients[1].critical);
    assert!(!g.patients[2].critical);
}

#[test]
fn doctor_fatigue_stops_at_the_actual_patient_failure_boundary() {
    let mut g = day();
    g.doctor.adjust(88, 0, 0, 0); // stress 98
    for _ in 0..2 {
        g.spawn(1);
        let p = g.patients.last_mut().unwrap();
        p.critical = true;
        p.stabilized = false;
        p.countdown = 5;
    }

    g.advance(10, false);

    assert_eq!(g.phase, "fail");
    assert_eq!(g.now, 485, "failure should be resolved at the actual event boundary");
    assert_eq!(g.stats.deaths, 2);
    assert_eq!(serde_json::to_value(&g.doctor).unwrap()["stress"], 99, "only five minutes of work elapsed before failure");
}

#[test]
fn doctor_exhaustion_precedes_patient_events_at_the_same_minute() {
    let mut g = day();
    g.doctor.adjust(89, 0, 0, 0); // stress 99
    g.spawn(1);
    g.patients[0].critical = true;
    g.patients[0].stabilized = false;
    g.patients[0].countdown = 5;

    g.advance(10, false);

    assert_eq!(g.phase, "fail");
    assert_eq!(g.now, 485);
    assert_eq!(serde_json::to_value(&g.doctor).unwrap()["stress"], 100);
    assert_eq!(g.stats.deaths, 1, "the patient and doctor both accrue the elapsed five minutes");
    assert_eq!(g.patients[0].countdown, 0);
}


#[test]
fn doctor_exhaustion_is_timestamped_at_the_five_minute_work_boundary() {
    let mut g = day();
    g.doctor.adjust(89, 0, 0, 0); // stress 99
    g.spawn(1);
    g.patients[0].critical = true;
    g.patients[0].stabilized = false;
    g.patients[0].countdown = 8;

    g.advance(10, false);

    assert_eq!(g.phase, "fail");
    assert_eq!(g.now, 485, "fatigue should be applied at minute five, not at the requested end");
    assert_eq!(g.stats.deaths, 0);
    assert_eq!(g.patients[0].countdown, 3);
}

#[test]
fn night_fatigue_uses_elapsed_work_only_through_event_boundaries() {
    let mut g = Game {
        phase: "game".into(),
        level: 2,
        now: 1020,
        end: 1920,
        ..Game::default()
    };
    g.doctor.adjust(80, 0, 0, 0); // stress 90
    for _ in 0..2 {
        g.spawn(1);
        let p = g.patients.last_mut().unwrap();
        p.critical = true;
        p.stabilized = false;
        p.countdown = 10;
    }

    g.advance(20, false);

    assert_eq!(g.phase, "fail");
    assert_eq!(g.now, 1030);
    assert_eq!(serde_json::to_value(&g.doctor).unwrap()["stress"], 93, "10 minutes add two work units and one night-fatigue unit");
    assert_eq!(g.stats.deaths, 2);
}
