use traffic_monitor_rs::taskbar_target::{TaskbarTarget, TaskbarTargetPreference as Choice};

fn targets(ids: &[&str]) -> Vec<TaskbarTarget> {
    ids.iter()
        .enumerate()
        .map(|(index, id)| TaskbarTarget {
            device: (*id).into(),
            label: format!("Display {}", index + 2),
        })
        .collect()
}

#[test]
fn selected_device_survives_renumbering_and_falls_back_primary_on_loss() {
    let choice = Choice::Device("monitor-B".into());
    assert_eq!(
        choice.secondary_index(&targets(&["monitor-A", "monitor-B"])),
        Some(1)
    );
    assert_eq!(
        choice.secondary_index(&targets(&["MONITOR-b", "monitor-A"])),
        Some(0)
    );
    assert_eq!(
        choice.secondary_index(&targets(&["monitor-A", "monitor-C"])),
        None
    );
    assert_eq!(choice, Choice::Device("monitor-B".into()));
    assert_eq!(choice.secondary_index(&targets(&["monitor-B"])), Some(0));
    assert_eq!(
        choice.secondary_index(&targets(&["monitor-B", "MONITOR-B"])),
        None
    );
}

#[test]
fn legacy_ordinal_binds_once_without_clamping_or_later_rebinding() {
    let bound = Choice::LegacySecondary(1).bind_legacy(&targets(&["monitor-A", "monitor-B"]));
    assert_eq!(bound, Choice::Device("monitor-B".into()));
    assert_eq!(bound.secondary_index(&targets(&["monitor-A"])), None);
    let missing = Choice::LegacySecondary(1).bind_legacy(&targets(&["monitor-A"]));
    assert_eq!(missing, Choice::LegacyUnavailable(1));
    assert_eq!(
        missing.bind_legacy(&targets(&["monitor-A", "monitor-C"])),
        missing
    );
    let unidentified = Choice::LegacySecondary(0).bind_legacy(&targets(&["", "monitor-B"]));
    assert_eq!(unidentified, Choice::LegacyUnavailable(0));
}

#[test]
fn checkbox_selection_retains_missing_devices_and_reads_old_single_target_json() {
    let old: Choice = serde_json::from_str(r#"{"device":"monitor-A"}"#).unwrap();
    let selected = old
        .with_checked(&Choice::Primary, true)
        .with_checked(&Choice::Device("monitor-B".into()), true);
    assert!(selected.includes(&old));
    assert!(selected.includes(&Choice::Device("MONITOR-b".into())));
    assert!(selected.includes(&Choice::Primary));
    let restored: Choice =
        serde_json::from_str(&serde_json::to_string(&selected).unwrap()).unwrap();
    assert_eq!(restored, selected);
    let only_b = selected
        .with_checked(&Choice::Primary, false)
        .with_checked(&old, false);
    assert_eq!(only_b.targets(), vec![Choice::Device("monitor-B".into())]);
    assert!(
        only_b
            .with_checked(&Choice::Device("MONITOR-B".into()), false)
            .validate()
            .is_err()
    );
    assert!(
        Choice::Selected {
            primary: false,
            devices: vec!["a".into(), "A".into()]
        }
        .validate()
        .is_err()
    );
    assert!(
        Choice::Selected {
            primary: true,
            devices: vec![String::new()]
        }
        .validate()
        .is_err()
    );
    let choices = traffic_monitor_rs::taskbar_target::choice_labels(
        &targets(&["monitor-A"]),
        None,
        &selected,
    );
    assert_eq!(choices.len(), 3);
    assert!(
        choices
            .iter()
            .any(|(target, _)| target.same_target(&Choice::Device("monitor-B".into())))
    );
}
