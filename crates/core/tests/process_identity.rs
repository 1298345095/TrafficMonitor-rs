use traffic_monitor_core::process_monitor::ProcessIdentity;

#[derive(serde::Serialize)]
struct PriorIdentity<'a> {
    pid: u32,
    started_at_100ns: Option<u64>,
    name: &'a str,
}

#[test]
fn identity_names_keep_the_existing_json_for_short_long_and_escaped_text() {
    let long_name = "非常长的完整进程名称.exe".repeat(80);
    for name in [
        "",
        "worker.exe",
        "12345678901234567890123",
        "123456789012345678901234",
        "中文进程.exe",
        "quoted\"\\\t\n\0.exe",
        long_name.as_str(),
    ] {
        let identity = ProcessIdentity {
            pid: 42,
            started_at_100ns: Some(123),
            name: name.into(),
        };
        let prior = PriorIdentity {
            pid: identity.pid,
            started_at_100ns: identity.started_at_100ns,
            name,
        };
        let bytes = serde_json::to_vec(&identity).unwrap();
        assert_eq!(bytes, serde_json::to_vec(&prior).unwrap());
        assert_eq!(
            serde_json::from_slice::<ProcessIdentity>(&bytes).unwrap(),
            identity
        );
        let retained = identity.clone();
        drop(identity);
        assert_eq!(retained.name.as_str(), name);
    }
}

#[test]
fn identity_name_order_matches_the_previous_string_order() {
    let long_name = "long process name ".repeat(40);
    let names = [
        "worker.exe",
        "Worker.exe",
        "中文.exe",
        "",
        long_name.as_str(),
    ];
    let mut expected = names.to_vec();
    expected.sort_unstable();
    let mut identities: Vec<_> = names
        .into_iter()
        .map(|name| ProcessIdentity {
            pid: 42,
            started_at_100ns: Some(123),
            name: name.into(),
        })
        .collect();
    identities.sort_unstable();
    assert_eq!(
        identities
            .iter()
            .map(|id| id.name.as_str())
            .collect::<Vec<_>>(),
        expected
    );
}
