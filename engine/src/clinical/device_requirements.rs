//! Case-authored alternatives, not a global device capability equivalence.
//! A canonical selection always wins its own slot, then each remaining slot
//! may consume one unused alias. Keep actual IDs for history and charge any
//! unconsumed selections as extras.
use super::*;

pub(super) struct DeviceMatch {
    pub missing: Vec<String>,
    pub extra: Vec<String>,
    pub matched: Vec<String>,
}

pub(super) fn match_devices(case: &V, required: &[String], selected: &[String]) -> DeviceMatch {
    let alternatives = case["deviceAlternatives"].as_object();
    let mut slots: Vec<Option<String>> = required.iter()
        .map(|id| selected.contains(id).then(|| id.clone()))
        .collect();
    // Reserve all exact matches before considering any case-authored alias.
    let mut used: std::collections::HashSet<String> = slots.iter()
        .flatten().cloned().collect();
    for (required_id, slot) in required.iter().zip(&mut slots) {
        if slot.is_some() { continue; }
        if let Some(accepted) = alternatives.and_then(|a| a.get(required_id)).and_then(V::as_array) {
            if let Some(id) = selected.iter().find(|id|
                !used.contains(*id) && accepted.iter().any(|a| a == id.as_str()))
            {
                used.insert(id.clone());
                *slot = Some(id.clone());
            }
        }
    }
    DeviceMatch {
        missing: required.iter().zip(&slots)
            .filter(|(_, hit)| hit.is_none()).map(|(id, _)| id.clone()).collect(),
        extra: selected.iter().filter(|id| !used.contains(*id)).cloned().collect(),
        matched: slots.into_iter().flatten().collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn selection(case: &V, required: &[&str], selected: &[&str]) -> DeviceMatch {
        match_devices(case, &required.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
            &selected.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn exact_match_wins_before_alternatives_and_each_device_is_consumed_once() {
        let case = json!({"deviceAlternatives":{"bp_monitor":["monitor_multi"]}});
        let a = selection(&case, &["bp_monitor"], &["monitor_multi"]);
        assert!(a.missing.is_empty() && a.extra.is_empty());
        assert_eq!(a.matched, ["monitor_multi"]);
        let a = selection(&case, &["bp_monitor"], &["monitor_multi","bp_monitor"]);
        assert_eq!(a.matched, ["bp_monitor"]);
        assert_eq!(a.extra, ["monitor_multi"]);
        assert!(a.missing.is_empty());
        let a = selection(&case, &["bp_monitor","monitor_multi"], &["monitor_multi"]);
        assert_eq!(a.matched, ["monitor_multi"]);
        assert_eq!(a.missing, ["bp_monitor"]);
        assert!(a.extra.is_empty());
        let a = selection(&case, &["bp_monitor","ecg_machine"], &["monitor_multi"]);
        assert_eq!(a.matched, ["monitor_multi"]);
        assert_eq!(a.missing, ["ecg_machine"]);
        let a = selection(&case, &["bp_monitor","ecg_machine"], &["monitor_multi","ecg_machine"]);
        assert!(a.missing.is_empty() && a.extra.is_empty());
        assert_eq!(a.matched, ["monitor_multi","ecg_machine"]);
        let a = selection(&json!({}), &["bp_monitor"], &["monitor_multi"]);
        assert_eq!(a.missing, ["bp_monitor"]);
        assert_eq!(a.extra, ["monitor_multi"]);
    }
}
