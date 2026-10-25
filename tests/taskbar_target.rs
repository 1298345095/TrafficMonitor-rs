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
