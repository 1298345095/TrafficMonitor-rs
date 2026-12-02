#[path = "../../../test_support/loopback_mdns.rs"]
mod loopback_mdns;
use loopback_mdns::{loopback_mdns_interval, loopback_mdns_topology};
use traffic_monitor_core::process_monitor::Direction;
use traffic_monitor_rs::process_ranking::ProcessRanking;
#[test]
fn loopback_top5_stays_live_when_lan_mdns_receives_recur() {
    use traffic_monitor_core::{
        network::NetworkSelection,
        process_monitor::{CaptureState, select_snapshot},
    };
    for mdns_recurs in [false, true] {
        let mut ranking = ProcessRanking::default();
        for sequence in 1..=4 {
            let input = loopback_mdns_interval(sequence, mdns_recurs && sequence % 2 == 0);
            let output = select_snapshot(
                input,
                NetworkSelection::Interface(1),
                &loopback_mdns_topology(),
            );
            ranking.observe(Some(&output));
            assert_eq!(
                ranking.state(),
                CaptureState::Available,
                "interval {sequence}, mDNS={mdns_recurs}"
            );
            let rows = ranking.top(Direction::Upload);
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].identity.pid, 7);
            assert!((rows[0].upload_bytes_per_second - 4096.0).abs() < f64::EPSILON);
            assert_eq!(output.unattributed_events, 0);
            assert_eq!(output.flows.len(), 1);
        }
    }
}
