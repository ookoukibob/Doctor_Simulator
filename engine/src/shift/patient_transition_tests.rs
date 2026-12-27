use super::*;

fn dying(status: &str, countdown: i32) -> Game {
    let mut g = Game {
        phase: "game".into(), difficulty: "hard".into(), mode: "endless".into(),
        critical_enabled: true, now: 480, end: 1020, next_arrival: 0, ..Game::default()
    };
    let index = all_cases().iter().position(|c| c["id"] == "psy_delirium_01").unwrap();
    g.spawn(index);
    let p = &mut g.patients[0];
    p.status = status.into();
    if status != "active" { p.slot.clear(); }
    p.critical = true;
    p.stabilized = false;
    p.countdown = countdown;
    p.critical_rescue_extension_used = true;
    p.critical_rescue_extension_minutes = 10;
    // Real service paths each populate a subset of these fields. This deliberately
    // combined chart characterizes complete terminal cleanup, including stale
    // queued work; it is not a claim that conflicting orders are legally issued.
    p.pending_exams = vec![PendingExam { id: "tsh".into(), due_at: 481 }];
    p.pending_referral = Some(PendingReferral { id: "fixture_referral".into(), due_at: 481 });
    p.exam_returning = status == "waiting";
    p.referral_returning = status == "waiting";
    p.exam_batch_done = vec!["先前未回床报告".into()];
    p.return_queue_due = Some(479);
    p.exam_followthrough = true;
    p.ward_plan_due_at = 481;
    p.ward_plan_orders = vec!["fixture_ward".into()];
    p.surgery_id = "fixture_surgery".into();
    p.surgery_preparing = true;
    p.surgery_prep_until = 481;
    p.surgery_until = 501;
    p.deterioration = 1e6;
    g
}

fn assert_terminal(g: &Game, i: usize) {
    let p = &g.patients[i];
    assert_eq!((p.status.as_str(),p.countdown),("deceased",0));
    assert!(p.critical && p.critical_rescue_extension_used);
    assert_eq!(p.critical_rescue_extension_minutes,10,"historical extension is not fresh clinical credit");
    assert!(p.slot.is_empty() && p.pending_exams.is_empty() && p.pending_referral.is_none() && p.exam_batch_done.is_empty());
    assert!(!p.referral_returning && !p.exam_returning && !p.exam_followthrough && p.return_queue_due.is_none());
    assert_eq!((p.ward_plan_due_at,p.surgery_prep_until,p.surgery_until),(0,0,0));
    assert!(p.ward_plan_orders.is_empty() && p.surgery_id.is_empty() && !p.surgery_preparing);
    assert!(p.exams.is_empty() && p.surgery_history.is_empty() && p.ward_plan_result.is_null());
    assert_eq!(g.notice_log.iter().filter(|n| n.patient==Some(i) && n.text=="不幸去世").count(),1);
}

#[test]
fn both_deadline_entries_clean_all_pending_work_once_even_after_reload() {
    for status in ["active","waiting","examining","referring"] {
        for boundary in [true,false] {
            let mut g = dying(status, if boundary { 0 } else { 1 });
            let before = g.coins;
            if boundary {
                assert!(g.expire_current_critical_deadlines());
                assert_eq!(g.now,480);
            } else {
                g.apply(&json!({"kind":"standby_until_event"})).unwrap();
                assert_eq!(g.now,481);
            }
            assert_terminal(&g,0);
            assert_eq!((g.stats.deaths,g.endless_deaths,g.coins),(1,1,before));
            let mut restored = Game::load(&serde_json::to_string(&g).unwrap()).unwrap();
            assert!(!restored.expire_current_critical_deadlines());
            assert!(!restored.record_patient_death(0), "a terminal chart cannot be charged twice");
            assert_terminal(&restored,0);
            assert_eq!((restored.stats.deaths,restored.endless_deaths,restored.coins),(1,1,before));
        }
    }
}

#[test]
fn simultaneous_expires_complete_the_minute_in_patient_order_before_failure() {
    for mode in ["campaign","endless"] {
        for boundary in [true,false] {
            let mut g=dying("examining", if boundary {0}else{1});
            g.mode=mode.into();
            g.patients.push(g.patients[0].clone());
            if mode=="endless" {g.endless_deaths=1;}
            if boundary { assert!(g.expire_current_critical_deadlines()); }
            else { g.apply(&json!({"kind":"standby_until_event"})).unwrap(); }
            assert_eq!(g.phase,"fail");
            assert_eq!(g.stats.deaths,2);
            assert_eq!(g.endless_deaths,if mode=="endless"{3}else{0});
            assert_terminal(&g,0);
            assert_terminal(&g,1);
            let deaths:Vec<_>=g.notice_log.iter().filter(|n|n.text=="不幸去世").map(|n|(n.at,n.patient)).collect();
            let at=480+i32::from(!boundary);
            assert_eq!(deaths,vec![(at,Some(0)),(at,Some(1))]);
            assert_eq!(g.stats.correct_treatments,0);
        }
    }
}
