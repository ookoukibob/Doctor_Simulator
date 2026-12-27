use super::*;

fn fixture(id: &str) -> (Game, usize) {
    let case = all_cases().iter().position(|c| c["id"] == id).unwrap();
    let c = &all_cases()[case];
    let mut g = Game {
        phase: "game".into(),
        now: 480,
        end: 1020,
        next_arrival: 1000,
        difficulty: "hard".into(),
        department: c["department"].as_str().unwrap().into(),
        ..Game::default()
    };
    g.spawn(case);
    let p = &mut g.patients[0];
    p.critical = false;
    p.countdown = 0;
    p.deterioration = 1e6;
    p.progression = 1e6;
    p.slot = "op-01".into();
    (g, case)
}

#[test]
fn ordered_missing_codes_preserve_labels_for_medication_review_and_ward() {
    let (mut g, case) = fixture("onc_rectal_01");
    let options = g.options(&g.patients[0]);
    assert_eq!(options["treatment"]["missing"], json!(["开具诊断"]));
    assert_eq!(
        options["treatment"]["missingCodes"],
        json!(["diagnosis_required"])
    );
    assert_eq!(options["treatment"]["drugBlockReason"], "prerequisites");
    g.apply(&json!({"kind":"diagnosis","i":0,"choices":[all_cases()[case]["correctDiagnosisId"]]}))
        .unwrap();
    let options = g.options(&g.patients[0]);
    assert_eq!(options["treatment"]["missing"], json!([]));
    assert_eq!(options["treatment"]["missingCodes"], json!([]));
    assert_eq!(options["treatment"]["drugBlockReason"], V::Null);
    assert_eq!(options["treatment"]["canOrderDrug"], true);

    let reviewed = all_cases()
        .iter()
        .find(|c| {
            regimens::requires_review(c)
                && !c["wardPlan"].is_object()
                && regimens::has_medication_route(c)
        })
        .unwrap();
    let (g, _) = fixture(reviewed["id"].as_str().unwrap());
    let options = g.options(&g.patients[0]);
    assert_eq!(
        options["treatment"]["missing"],
        json!(["确认正确诊断", "知情人访谈"])
    );
    assert_eq!(
        options["treatment"]["missingCodes"],
        json!(["correct_diagnosis_required", "informant_interview_required"])
    );

    let (g, _) = fixture("psy_acute_toxic_delirium_huang");
    let options = g.options(&g.patients[0]);
    assert_eq!(
        options["wardPlan"]["missing"],
        json!([
            "确认首诊诊断",
            "完成首诊监护",
            "收治入院",
            "等待肾功能回报",
            "等待血气分析回报"
        ])
    );
    assert_eq!(
        options["wardPlan"]["missingCodes"],
        json!([
            "correct_diagnosis_required",
            "initial_monitoring_required",
            "admission_required",
            "ward_renal_report_required",
            "ward_abg_report_required"
        ])
    );
    assert_eq!(options["treatment"]["drugBlockReason"], "ward_plan");
}

#[test]
fn reassessment_missing_codes_are_stable_even_with_authored_exam_prompt() {
    let (g, case) = fixture("exp_psy_acute_fire_hall");
    let c = &all_cases()[case];
    let options = g.options(&g.patients[0]);
    assert_eq!(
        options["reassessment"]["missing"],
        json!([
            "确认首诊诊断",
            "完成首诊治疗并稳定病情",
            "收治入院",
            "完成知情人访谈",
            c["reassessment"]["examPrompt"]
        ])
    );
    assert_eq!(
        options["reassessment"]["missingCodes"],
        json!([
            "correct_diagnosis_required",
            "initial_treatment_stability_required",
            "admission_required",
            "informant_interview_required",
            "reassessment_exam_required"
        ])
    );
    let (g, _) = fixture("psy_anxiety_01");
    let options = g.options(&g.patients[0]);
    assert_eq!(options["reassessment"]["missing"], json!([]));
    assert_eq!(options["reassessment"]["missingCodes"], json!([]));
}
