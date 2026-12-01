use serde::Serialize;
use std::{
    io,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, SyncSender},
    },
    time::{Duration, Instant},
};
pub(super) const WIN32_NODE_CAP: usize = 128;
pub(super) const OUTPUT_BYTE_CAP: usize = 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub(super) struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub(super) struct Identity {
    pub hwnd: u64,
    pub pid: u32,
    pub created_filetime: u64,
}
#[derive(Debug, Default, Serialize)]
pub(super) struct OsVersion {
    pub major: u32,
    pub minor: u32,
    pub build: u32,
    pub native_arch: u16,
    pub manifest_verified: bool,
    pub reported: Option<[u32; 3]>,
    pub native_status: Option<i32>,
    pub native_verified: bool,
}
impl OsVersion {
    pub fn from_readings(
        manifest_verified: bool,
        native_arch: u16,
        reported: Option<[u32; 3]>,
        native: Option<(i32, [u32; 3])>,
    ) -> Self {
        let native_verified = native
            .is_some_and(|(status, numbers)| status == 0 && numbers[0] >= 10 && numbers[2] > 0);
        let numbers = if native_verified {
            native.expect("verified native reading").1
        } else {
            reported.unwrap_or_default()
        };
        Self {
            major: numbers[0],
            minor: numbers[1],
            build: numbers[2],
            native_arch,
            manifest_verified,
            reported,
            native_status: native.map(|value| value.0),
            native_verified,
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize)]
pub(super) enum Class {
    #[serde(rename = "Shell_TrayWnd")]
    Root,
    #[serde(rename = "Windows.UI.Composition.DesktopWindowContentBridge")]
    Bridge,
    #[serde(rename = "ReBarWindow32")]
    Rebar,
    #[serde(rename = "WorkerW")]
    Worker,
    #[serde(rename = "MSTaskSwWClass")]
    Switcher,
    #[serde(rename = "MSTaskListWClass")]
    TaskList,
    #[serde(rename = "Start")]
    Start,
    #[serde(rename = "TrayNotifyWnd")]
    Notify,
}
#[derive(Debug, Serialize)]
pub(super) struct Window {
    pub class: Class,
    pub hwnd: u64,
    pub parent: u64,
    pub pid: u32,
    pub bounds: Rect,
    pub client_screen: Rect,
    pub dpi: u32,
    pub awareness: i32,
    pub visible: bool,
}
#[derive(Debug, Serialize)]
pub(super) struct NativeFailure {
    pub stage: NativeStage,
    pub code: Option<i32>,
}
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum NativeStage {
    Version,
    Manifest,
    Coordinates,
    FindRoot,
    VerifyExplorer,
    Windows,
}
#[derive(Debug, Default, Serialize)]
pub(super) struct Win32Snapshot {
    pub identity: Option<Identity>,
    pub windows: Vec<Window>,
    pub unknown_classes: u32,
    pub external_nodes: u32,
    pub truncated: bool,
    pub coordinate_space_verified: bool,
    pub failures: Vec<NativeFailure>,
}
#[derive(Debug, Serialize)]
pub(super) struct Report {
    pub schema: u32,
    pub build_id: &'static str,
    pub evidence_scope: &'static str,
    pub capture_state: &'static str,
    pub coordinate_space: &'static str,
    pub deadline_scope: &'static str,
    pub uia_deadline_ms: u128,
    pub uia_node_cap: usize,
    pub uia_depth_cap: usize,
    pub uia_byte_cap: usize,
    pub win32_node_cap: usize,
    pub output_byte_cap: usize,
    pub started_unix_ms: u128,
    pub elapsed_ms: u128,
    pub version_trusted: bool,
    pub root_changed: bool,
    pub os: OsVersion,
    pub win32: Win32Snapshot,
    pub root_after: Option<Identity>,
    pub uia: UiaReport,
}
impl Report {
    pub fn finish(
        os: OsVersion,
        win32: Win32Snapshot,
        root_after: Option<Identity>,
        uia: UiaReport,
        started_unix_ms: u128,
        elapsed_ms: u128,
    ) -> Self {
        let version_trusted = os.manifest_verified
            && os.native_verified
            && os.reported == Some([os.major, os.minor, os.build]);
        let root_changed = win32
            .identity
            .is_some_and(|identity| Some(identity) != root_after);
        let coordinates_verified = win32.coordinate_space_verified && uia.coordinate_space_verified;
        let observed = version_trusted
            && os.native_arch != 0
            && win32.identity.is_some()
            && coordinates_verified
            && !win32.truncated
            && win32.failures.is_empty()
            && uia.state == State::Observed
            && !root_changed;
        let limits = Limits::default();
        Self {
            schema: 1,
            build_id: traffic_monitor_rs::diagnostics::BUILD_ID,
            evidence_scope: "bounded_read_only_metadata_not_reservation_proof",
            capture_state: if observed { "observed" } else { "partial" },
            coordinate_space: if coordinates_verified {
                "physical_screen_px"
            } else {
                "unknown"
            },
            deadline_scope: "uia_worker_only_excludes_win32_and_output_io",
            uia_deadline_ms: limits.budget.as_millis(),
            uia_node_cap: limits.max_nodes,
            uia_depth_cap: limits.max_depth,
            uia_byte_cap: limits.max_bytes,
            win32_node_cap: WIN32_NODE_CAP,
            output_byte_cap: OUTPUT_BYTE_CAP,
            started_unix_ms,
            elapsed_ms,
            version_trusted,
            root_changed,
            os,
            win32,
            root_after,
            uia,
        }
    }
    pub fn encode(&mut self, cap: usize) -> io::Result<Vec<u8>> {
        let mut bytes = serde_json::to_vec(self)?;
        if bytes.len() > cap {
            self.capture_state = "partial";
            self.uia.state = State::ByteCap;
            self.uia.nodes.clear();
            bytes = serde_json::to_vec(self)?;
        }
        if bytes.len() > cap {
            self.win32.truncated = true;
            self.win32.windows.clear();
            bytes = serde_json::to_vec(self)?;
        }
        if bytes.len() > cap {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                traffic_monitor_rs::localization::text(
                    "ui.the_observation_exceeds_the_output_byte_cap",
                ),
            ));
        }
        Ok(bytes)
    }
}
#[derive(Debug, Serialize)]
pub(super) struct Node {
    pub path: Vec<u16>,
    pub pid: u32,
    pub role: i32,
    pub hwnd: u64,
    pub bounds: Rect,
    pub offscreen: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum State {
    Observed,
    NotAttempted,
    Deadline,
    ProviderError,
    Disconnected,
    NodeCap,
    DepthCap,
    ByteCap,
    ErrorCap,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Stage {
    Initialize,
    ConnectRoot,
    Walk,
    Properties,
    Complete,
}
#[derive(Debug, Serialize)]
pub(super) struct Failure {
    pub stage: Stage,
    pub hresult: i32,
}
pub(super) enum Event {
    CoordinateSpaceVerified,
    Stage(Stage),
    Node(Node),
    Error(Failure),
    Finished {
        visited: u32,
        external_nodes: u32,
        cap: Option<State>,
    },
}
#[derive(Clone, Copy)]
pub(super) struct Limits {
    pub budget: Duration,
    pub max_nodes: usize,
    pub max_depth: usize,
    pub max_bytes: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            budget: Duration::from_secs(3),
            max_nodes: 256,
            max_depth: 16,
            max_bytes: 512 * 1024,
        }
    }
}
#[derive(Debug, Serialize)]
pub(super) struct UiaReport {
    pub coordinate_space_verified: bool,
    pub state: State,
    pub stage: Stage,
    pub nodes: Vec<Node>,
    pub failures: Vec<Failure>,
    pub elapsed_ms: u128,
    // Only the worker's terminal summary can confirm these totals. A deadline,
    // receiver budget, or disconnect can occur before that summary arrives.
    pub visited: Option<u32>,
    pub external_nodes: Option<u32>,
}
pub(super) fn collect(
    limits: Limits,
    producer: impl FnOnce(SyncSender<Event>, Arc<AtomicBool>) + Send + 'static,
) -> io::Result<UiaReport> {
    let (tx, rx) = mpsc::sync_channel(1);
    let cancel = Arc::new(AtomicBool::new(false));
    let worker_cancel = Arc::clone(&cancel);
    let started = Instant::now();
    std::thread::Builder::new()
        .name("native11-uia-observer".into())
        .spawn(move || producer(tx, worker_cancel))?;
    let mut report = UiaReport {
        coordinate_space_verified: false,
        state: State::Observed,
        stage: Stage::Initialize,
        nodes: Vec::new(),
        failures: Vec::new(),
        elapsed_ms: 0,
        visited: None,
        external_nodes: None,
    };
    let mut bytes = 0;
    loop {
        let Some(remaining) = limits
            .budget
            .checked_sub(started.elapsed())
            .filter(|remaining| !remaining.is_zero())
        else {
            report.state = State::Deadline;
            break;
        };
        match rx.recv_timeout(remaining) {
            Ok(Event::CoordinateSpaceVerified) => report.coordinate_space_verified = true,
            Ok(Event::Stage(stage)) => report.stage = stage,
            Ok(Event::Node(node)) => {
                if node.path.len() > limits.max_depth {
                    report.state = State::DepthCap;
                    break;
                }
                let size = serde_json::to_vec(&node)?.len();
                if bytes + size > limits.max_bytes {
                    report.state = State::ByteCap;
                    break;
                }
                if report.nodes.len() >= limits.max_nodes {
                    report.state = State::NodeCap;
                    break;
                }
                bytes += size;
                report.nodes.push(node);
            }
            Ok(Event::Error(error)) => {
                report.state = State::ProviderError;
                report.stage = error.stage;
                report.failures.push(error);
                if report.failures.len() >= 64 {
                    report.state = State::ErrorCap;
                    break;
                }
            }
            Ok(Event::Finished {
                visited,
                external_nodes,
                cap,
            }) => {
                report.visited = Some(visited);
                report.external_nodes = Some(external_nodes);
                if let Some(cap) = cap {
                    report.state = cap;
                }
                if external_nodes > 0 && report.state == State::Observed {
                    report.state = State::ProviderError;
                }
                report.stage = Stage::Complete;
                break;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                report.state = State::Deadline;
                break;
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                report.state = State::Disconnected;
                break;
            }
        }
    }
    cancel.store(true, Ordering::Release);
    report.elapsed_ms = started.elapsed().as_millis();
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::mpsc, time::Duration};

    fn node(path: Vec<u16>) -> Node {
        Node {
            path,
            pid: 7,
            role: 50000,
            hwnd: 0,
            bounds: Rect {
                left: 0,
                top: 0,
                right: 1,
                bottom: 1,
            },
            offscreen: false,
        }
    }

    #[test]
    fn byte_depth_and_error_budgets_stop_a_controlled_provider_with_explicit_partial_states() {
        let byte = collect(
            Limits {
                max_bytes: 1,
                ..Limits::default()
            },
            |sender, _| {
                let _ = sender.send(Event::Node(node(vec![])));
            },
        )
        .unwrap();
        assert_eq!(byte.state, State::ByteCap);
        assert!(byte.nodes.is_empty());
        assert!(byte.visited.is_none());
        assert!(byte.external_nodes.is_none());
        let depth = collect(
            Limits {
                max_depth: 1,
                ..Limits::default()
            },
            |sender, _| {
                let _ = sender.send(Event::Node(node(vec![0, 0])));
            },
        )
        .unwrap();
        assert_eq!(depth.state, State::DepthCap);
        assert!(depth.visited.is_none());
        assert!(depth.external_nodes.is_none());
        let errors = collect(Limits::default(), |sender, _| {
            for _ in 0..100 {
                if sender
                    .send(Event::Error(Failure {
                        stage: Stage::Properties,
                        hresult: -1,
                    }))
                    .is_err()
                {
                    break;
                }
            }
        })
        .unwrap();
        assert_eq!(errors.state, State::ErrorCap);
        assert_eq!(errors.failures.len(), 64);
        assert!(errors.visited.is_none());
        assert!(errors.external_nodes.is_none());
    }
    #[test]
    fn only_a_terminal_worker_summary_confirms_visit_and_exclusion_totals() {
        let disconnected = collect(Limits::default(), |sender, _| {
            sender.send(Event::Node(node(vec![]))).unwrap();
        })
        .unwrap();
        assert_eq!(disconnected.state, State::Disconnected);
        assert_eq!(disconnected.nodes.len(), 1);
        assert!(disconnected.visited.is_none());
        assert!(disconnected.external_nodes.is_none());
        let summarized = collect(Limits::default(), |sender, _| {
            sender.send(Event::Node(node(vec![]))).unwrap();
            sender
                .send(Event::Finished {
                    visited: 3,
                    external_nodes: 2,
                    cap: None,
                })
                .unwrap();
        })
        .unwrap();
        assert_eq!(summarized.state, State::ProviderError);
        let json = serde_json::to_value(summarized).unwrap();
        assert_eq!(json["visited"], 3);
        assert_eq!(json["external_nodes"], 2);
        assert_eq!(json["nodes"].as_array().unwrap().len(), 1);
    }
    #[test]
    fn deadline_returns_observed_scalars_as_partial_without_joining_a_blocked_provider() {
        let (release, blocked) = mpsc::channel();
        let report = collect(
            Limits {
                budget: Duration::from_millis(500),
                ..Limits::default()
            },
            move |sender, _| {
                sender
                    .send(Event::Node(Node {
                        path: vec![0],
                        pid: 7,
                        role: 50000,
                        hwnd: 0,
                        bounds: Rect {
                            left: 20,
                            top: 100,
                            right: 60,
                            bottom: 140,
                        },
                        offscreen: false,
                    }))
                    .unwrap();
                sender.send(Event::Node(node(vec![1]))).unwrap();
                blocked.recv().unwrap();
            },
        )
        .unwrap();
        assert_eq!(report.state, State::Deadline);
        assert_eq!(report.nodes.len(), 2);
        assert_eq!(report.nodes[0].role, 50000);
        release.send(()).unwrap();
        let json = serde_json::to_value(&report).unwrap();
        assert!(
            json["visited"].is_null(),
            "no final summary: visited count is unknown, not zero"
        );
        assert!(
            json["external_nodes"].is_null(),
            "no final summary: excluded count is unknown, not zero"
        );
        assert_eq!(json["nodes"][0]["pid"], 7);
        assert!(json["nodes"][0].get("name").is_none());
        assert!(json["nodes"][0].get("automation_id").is_none());
        assert!(json["nodes"][0].get("payload").is_none());
    }
    #[test]
    fn compatibility_version_and_recycled_pid_never_become_trusted_complete_evidence() {
        let before = Identity {
            hwnd: 1,
            pid: 7,
            created_filetime: 11,
        };
        let after = Identity {
            created_filetime: 12,
            ..before
        };
        let report = Report::finish(
            OsVersion {
                major: 6,
                minor: 2,
                build: 9200,
                native_arch: 9,
                manifest_verified: false,
                ..OsVersion::default()
            },
            Win32Snapshot {
                identity: Some(before),
                ..Win32Snapshot::default()
            },
            Some(after),
            UiaReport {
                coordinate_space_verified: false,
                state: State::Observed,
                stage: Stage::Complete,
                nodes: vec![],
                failures: vec![],
                elapsed_ms: 0,
                visited: Some(0),
                external_nodes: Some(0),
            },
            0,
            0,
        );
        let value = serde_json::to_value(report).unwrap();
        assert_eq!(value["capture_state"], "partial");
        assert_eq!(value["version_trusted"], false);
        assert_eq!(value["root_changed"], true);
        assert_eq!(value["win32"]["identity"]["pid"], 7);
    }
    #[test]
    fn failed_uia_initialization_cannot_claim_verified_physical_coordinates() {
        let uia = collect(Limits::default(), |sender, _| {
            sender
                .send(Event::Error(Failure {
                    stage: Stage::Initialize,
                    hresult: -1,
                }))
                .unwrap();
        })
        .unwrap();
        let report = Report::finish(
            OsVersion::default(),
            Win32Snapshot {
                coordinate_space_verified: true,
                ..Win32Snapshot::default()
            },
            None,
            uia,
            0,
            0,
        );
        assert_eq!(report.coordinate_space, "unknown");
        assert_eq!(report.capture_state, "partial");
    }

    #[test]
    fn manifest_does_not_make_a_compatibility_mode_build_the_actual_native_build() {
        let os =
            OsVersion::from_readings(true, 0x8664, Some([6, 2, 9200]), Some((0, [10, 0, 26100])));
        assert_eq!((os.major, os.minor, os.build), (10, 0, 26100));
        let identity = Identity {
            hwnd: 1,
            pid: 7,
            created_filetime: 11,
        };
        let report = Report::finish(
            os,
            Win32Snapshot {
                identity: Some(identity),
                coordinate_space_verified: true,
                ..Win32Snapshot::default()
            },
            Some(identity),
            UiaReport {
                coordinate_space_verified: false,
                state: State::Observed,
                stage: Stage::Complete,
                nodes: vec![],
                failures: vec![],
                elapsed_ms: 0,
                visited: Some(0),
                external_nodes: Some(0),
            },
            0,
            0,
        );
        assert!(!report.version_trusted);
        assert_eq!(report.capture_state, "partial");
    }
}
