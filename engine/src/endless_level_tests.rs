use super::*;

#[test]
fn endless_next_shift_checks_i32_level_boundary_before_mutation() {
    let mut below_limit = Game {
        phase: "handoff".into(),
        mode: "endless".into(),
        level: i32::MAX - 1,
        ..Game::default()
    };
    below_limit.apply(&json!({"kind": "next"})).unwrap();
    assert_eq!(below_limit.level, i32::MAX);

    let mut at_limit = Game {
        phase: "handoff".into(),
        mode: "endless".into(),
        level: i32::MAX,
        department: "psychiatry".into(),
        ..Game::default()
    };
    let before = at_limit.clone();
    let error = at_limit
        .apply(&json!({"kind": "next", "department": "cardiology"}))
        .unwrap_err();

    assert!(error.contains("班次上限"));
    assert_eq!(at_limit.level, before.level);
    assert_eq!(at_limit.department, before.department);
    assert_eq!(at_limit.phase, before.phase);
    assert_eq!(at_limit.patients.len(), before.patients.len());
}
