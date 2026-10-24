#![allow(
    unsafe_code,
    reason = "creation identity of fixture-owned inert child processes"
)]
use std::{
    io::{BufRead, Write},
    process::{Child, Command, Stdio},
};
use traffic_monitor_rs::{
    process_actions::{Action, ActionOutcome, ActionRequest, ActionTarget, perform},
    process_monitor::ProcessIdentity,
};
use windows::Win32::{
    Foundation::{CloseHandle, FILETIME},
    System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
};

#[test]
#[ignore = "child-only inert fixture, explicitly launched by the owning native behavior tests"]
fn inert_child_fixture() {
    assert!(std::env::var_os("TM_ACTION_INERT_CHILD").is_some());
    println!("TM_ACTION_READY");
    std::io::stdout().flush().unwrap();
    let mut line = String::new();
    std::io::stdin().read_line(&mut line).unwrap();
}
struct OwnedChild(
    Child,
    #[allow(
        dead_code,
        reason = "retain the stdout reader so normal child harness shutdown cannot hit a broken pipe"
    )]
    std::io::BufReader<std::process::ChildStdout>,
);
impl Drop for OwnedChild {
    fn drop(&mut self) {
        if self.0.try_wait().unwrap().is_none() {
            self.0.kill().unwrap();
        }
        self.0.wait().unwrap();
    }
}
fn child() -> (OwnedChild, ActionTarget) {
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "inert_child_fixture",
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .env("TM_ACTION_INERT_CHILD", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut reader = std::io::BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    loop {
        assert!(
            reader.read_line(&mut line).unwrap() > 0,
            "child exited before ready"
        );
        if line.contains("TM_ACTION_READY") {
            break;
        }
        line.clear();
    }
    let mut birth = FILETIME::default();
    let mut exit = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    // SAFETY: query-only handle is for this fixture's retained Child; outputs are initialized and owned.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, child.id()).unwrap();
        GetProcessTimes(
            handle,
            &raw mut birth,
            &raw mut exit,
            &raw mut kernel,
            &raw mut user,
        )
        .unwrap();
        CloseHandle(handle).unwrap();
    }
    let target = ActionTarget {
        identity: ProcessIdentity {
            pid: child.id(),
            started_at_100ns: Some(
                u64::from(birth.dwLowDateTime) | u64::from(birth.dwHighDateTime) << 32,
            ),
            name: "owned-inert-fixture.exe".into(),
        },
        path: Some(std::env::current_exe().unwrap()),
        path_error: None,
    };
    (OwnedChild(child, reader), target)
}

#[test]
fn native_end_requires_consent_and_matching_birth_and_only_ends_selected_owned_instance() {
    let (mut selected, target) = child();
    let (mut other, _) = child();
    assert_eq!(
        perform(&ActionRequest {
            target: target.clone(),
            action: Action::Terminate { confirmed: false }
        }),
        ActionOutcome::Cancelled
    );
    assert!(selected.0.try_wait().unwrap().is_none());
    let mut wrong = target.clone();
    wrong.identity.started_at_100ns = wrong.identity.started_at_100ns.map(|birth| birth + 1);
    assert_eq!(
        perform(&ActionRequest {
            target: wrong,
            action: Action::Terminate { confirmed: true }
        }),
        ActionOutcome::IdentityChanged
    );
    assert!(selected.0.try_wait().unwrap().is_none());
    let mut unknown = target.clone();
    unknown.identity.started_at_100ns = None;
    assert_eq!(
        perform(&ActionRequest {
            target: unknown,
            action: Action::Terminate { confirmed: true }
        }),
        ActionOutcome::IdentityUnavailable
    );
    assert!(selected.0.try_wait().unwrap().is_none());
    assert_eq!(
        perform(&ActionRequest {
            target,
            action: Action::Terminate { confirmed: true }
        }),
        ActionOutcome::Terminated
    );
    assert!(selected.0.try_wait().unwrap().is_some());
    assert!(other.0.try_wait().unwrap().is_none());
}

#[test]
fn owned_instance_that_exits_before_action_is_reported_without_another_termination() {
    let (mut child, target) = child();
    drop(child.0.stdin.take());
    assert!(child.0.wait().unwrap().success());
    assert_eq!(
        perform(&ActionRequest {
            target,
            action: Action::Terminate { confirmed: true }
        }),
        ActionOutcome::AlreadyExited
    );
}
