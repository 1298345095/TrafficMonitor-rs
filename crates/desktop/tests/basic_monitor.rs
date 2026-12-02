use traffic_monitor_rs::monitor::MemoryReading;

#[test]
fn ordinary_user_can_read_real_physical_memory() {
    match MemoryReading::sample() {
        MemoryReading::Available {
            used_bytes,
            total_bytes,
        } => {
            assert!(total_bytes > 0, "physical memory total must be positive");
            assert!(
                used_bytes <= total_bytes,
                "used memory cannot exceed physical total"
            );
        }
        MemoryReading::Unavailable { error_code } => panic!("memory sampling failed: {error_code}"),
    }
}

#[test]
fn memory_display_has_units_and_does_not_disguise_failure_as_zero() {
    let reading = MemoryReading::Available {
        used_bytes: 4 * 1024 * 1024 * 1024,
        total_bytes: 16 * 1024 * 1024 * 1024,
    };
    assert_eq!(reading.display_text(), "内存：4096 MiB / 16384 MiB (25%)");
    assert_eq!(
        MemoryReading::Unavailable {
            error_code: -2_147_024_891
        }
        .display_text(),
        "内存：不可用（错误 0x80070005）"
    );
}
