//! Explicit real-DPI observation; this module never changes system scaling or window creation awareness.
use super::{process_details_window::ProcessDetailsWindow, sequence::Transition};
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    fs::{self, File, OpenOptions},
    io::Write,
    path::Path,
    rc::Rc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use traffic_monitor_rs::{
    diagnostics::BUILD_ID,
    process_details::{ProcessDetailsModel, ProcessDetailsSettings, ProcessSort},
    process_monitor::ProcessMonitorHandle,
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, RECT, WPARAM},
        Graphics::Gdi::{GetObjectW, HGDIOBJ, LOGFONTW},
        UI::{
            Controls::{
                HDI_FORMAT, HDITEMW, HDM_GETITEMW, LVM_ENSUREVISIBLE, LVM_GETCOLUMNWIDTH,
                LVM_GETHEADER, LVM_GETITEMCOUNT, LVM_GETTOPINDEX, LVM_SCROLL, LVN_COLUMNCLICK,
                NMHDR, NMLISTVIEW,
            },
            HiDpi::{
                AreDpiAwarenessContextsEqual, DPI_AWARENESS_CONTEXT,
                DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetAwarenessFromDpiAwarenessContext,
                GetDpiForWindow, GetWindowDpiAwarenessContext, SetThreadDpiAwarenessContext,
            },
            WindowsAndMessaging::{
                FindWindowExW, GetClientRect, GetDlgItem, GetScrollPos, GetWindowRect,
                GetWindowThreadProcessId, IsWindow, IsWindowVisible, MINMAXINFO, SB_HORZ,
                SWP_NOACTIVATE, SWP_NOZORDER, SendMessageW, SetWindowPos, WM_CLOSE, WM_GETFONT,
                WM_GETMINMAXINFO, WM_NOTIFY,
            },
        },
    },
    core::w,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

// Only physical-coordinate queries/resizes use this scoped context, after production creation.
// It is always dropped before calling the production window factory or message pump.
struct PhysicalQuery(DPI_AWARENESS_CONTEXT);
impl PhysicalQuery {
    fn enter() -> windows::core::Result<Self> {
        // SAFETY: thread-local context; Drop restores the exact previous context.
        let previous =
            unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        if previous.0.is_null() {
            Err(windows::core::Error::from_thread())
        } else {
            Ok(Self(previous))
        }
    }
}
impl Drop for PhysicalQuery {
    fn drop(&mut self) {
        // SAFETY: this guard remains on the thread that created it.
        unsafe {
            SetThreadDpiAwarenessContext(self.0);
        }
    }
}

pub fn owned_window() -> Result<HWND> {
    let mut after = None;
    loop {
        // SAFETY: enumerates top-level windows on this thread's desktop; no mutation.
        let window =
            unsafe { FindWindowExW(None, after, w!("TrafficMonitorRs.ProcessDetails.v1"), None) }?;
        let mut pid = 0;
        // SAFETY: writable PID output; the HWND was just found and is checked before use.
        unsafe {
            GetWindowThreadProcessId(window, Some(&raw mut pid));
        }
        if pid == std::process::id() {
            return Ok(window);
        }
        after = Some(window);
    }
}

fn bounds(window: HWND, client: bool) -> windows::core::Result<[i32; 4]> {
    let mut rect = RECT::default();
    // SAFETY: writable RECT and a live fixture-owned HWND; query only.
    unsafe {
        if client {
            GetClientRect(window, &raw mut rect)?;
        } else {
            GetWindowRect(window, &raw mut rect)?;
        }
    }
    Ok([rect.left, rect.top, rect.right, rect.bottom])
}

fn context(window: HWND) -> (i32, bool) {
    // SAFETY: query-only APIs on the owned live window.
    unsafe {
        let value = GetWindowDpiAwarenessContext(window);
        (
            GetAwarenessFromDpiAwarenessContext(value).0,
            AreDpiAwarenessContextsEqual(value, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)
                .as_bool(),
        )
    }
}

pub fn observe(window: HWND) -> Result<Value> {
    let _physical = PhysicalQuery::enter()?;
    let mut pid = 0;
    // SAFETY: output lives through the query; no foreign HWND is accepted below.
    unsafe {
        GetWindowThreadProcessId(window, Some(&raw mut pid));
    }
    if pid != std::process::id() {
        return Err("details HWND does not belong to this fixture lifetime".into());
    }
    let (awareness, per_monitor_v2) = context(window);
    // SAFETY: IDs belong to the production details window; all queries are synchronous.
    unsafe {
        let list = GetDlgItem(Some(window), 2800)?;
        let font = SendMessageW(list, WM_GETFONT, None, None);
        let mut description = LOGFONTW::default();
        let font_read = GetObjectW(
            HGDIOBJ(font.0 as *mut _),
            i32::try_from(size_of::<LOGFONTW>())?,
            Some((&raw mut description).cast()),
        );
        let mut minimum = MINMAXINFO::default();
        SendMessageW(
            window,
            WM_GETMINMAXINFO,
            None,
            Some(LPARAM((&raw mut minimum) as isize)),
        );
        let columns: Vec<_> = (0..8)
            .map(|index| SendMessageW(list, LVM_GETCOLUMNWIDTH, Some(WPARAM(index)), None).0)
            .collect();
        let children: Vec<_> = [2800, 2801, 2802, 2803].into_iter().map(|id| -> Result<Value> {
            let child = GetDlgItem(Some(window), id)?;
            let (child_awareness, child_v2) = context(child);
            Ok(json!({"id":id,"hwnd":child.0 as usize,"dpi":GetDpiForWindow(child),"awareness":child_awareness,"per_monitor_v2":child_v2,"bounds":bounds(child,false)?}))
        }).collect::<Result<_>>()?;
        Ok(
            json!({"hwnd":window.0 as usize,"pid":pid,"dpi":GetDpiForWindow(window),"awareness":awareness,"per_monitor_v2":per_monitor_v2,"visible":IsWindowVisible(window).as_bool(),"bounds":bounds(window,false)?,"client_bounds":bounds(window,true)?,"minimum_pixels":[minimum.ptMinTrackSize.x,minimum.ptMinTrackSize.y],"font_height":if font_read>0 {Some(description.lfHeight)} else {None},"column_widths":columns,"row_count":SendMessageW(list,LVM_GETITEMCOUNT,None,None).0,"top_row":SendMessageW(list,LVM_GETTOPINDEX,None,None).0,"horizontal_scroll":GetScrollPos(list,SB_HORZ),"children":children}),
        )
    }
}

fn write_record(file: &mut File, value: &Value) -> Result<()> {
    serde_json::to_writer(&mut *file, value)?;
    writeln!(file)?;
    file.flush()?;
    Ok(())
}

fn resize_dips(window: HWND, width: i32, height: i32) -> Result<()> {
    let _physical = PhysicalQuery::enter()?;
    // SAFETY: acts only on this fixture's owned window after creation, in physical coordinates.
    unsafe {
        let dpi = i32::try_from(GetDpiForWindow(window))?;
        SetWindowPos(
            window,
            None,
            80,
            80,
            width * dpi / 96,
            height * dpi / 96,
            SWP_NOACTIVATE | SWP_NOZORDER,
        )?;
    }
    Ok(())
}

#[allow(
    clippy::too_many_lines,
    reason = "bounded native minimum, scroll, save and recreate observations share owned window lifetimes"
)]
fn round_trip(
    evidence: &Path,
    root: &Path,
    owner: HWND,
    view: ProcessDetailsWindow,
    model: Rc<RefCell<ProcessDetailsModel>>,
    monitor: ProcessMonitorHandle,
    file: &mut File,
) -> Result<()> {
    let window = owned_window()?;
    resize_dips(window, 640, 360)?;
    super::pump(&view, Duration::from_millis(300));
    let minimum = observe(window)?;
    let dpi = minimum["dpi"].as_i64().ok_or("missing DPI")?;
    let rect = minimum["bounds"].as_array().ok_or("missing bounds")?;
    if rect[2].as_i64().unwrap_or(0) - rect[0].as_i64().unwrap_or(0) != 640 * dpi / 96
        || rect[3].as_i64().unwrap_or(0) - rect[1].as_i64().unwrap_or(0) != 360 * dpi / 96
        || minimum["minimum_pixels"] != json!([640 * dpi / 96, 360 * dpi / 96])
        || minimum["font_height"].as_i64() != Some(-(14 * dpi / 96))
    {
        return Err("logical minimum did not match physical window dimensions".into());
    }
    write_record(file, &json!({"event":"logical_minimum","window":minimum}))?;
    // SAFETY: valid notification structures and list HWND are synchronous and fixture-owned.
    unsafe {
        let list = GetDlgItem(Some(window), 2800)?;
        let mut sort = NMLISTVIEW {
            hdr: NMHDR {
                hwndFrom: list,
                idFrom: 2800,
                code: LVN_COLUMNCLICK,
            },
            iSubItem: 0,
            ..Default::default()
        };
        SendMessageW(
            window,
            WM_NOTIFY,
            Some(WPARAM(2800)),
            Some(LPARAM((&raw mut sort) as isize)),
        );
        SendMessageW(list, LVM_ENSUREVISIBLE, Some(WPARAM(590)), None);
        SendMessageW(list, LVM_SCROLL, Some(WPARAM(600)), None);
    }
    super::pump(&view, Duration::from_millis(300));
    let scrolled = observe(window)?;
    if scrolled["top_row"].as_i64().unwrap_or(0) <= 0
        || scrolled["horizontal_scroll"].as_i64().unwrap_or(0) <= 0
    {
        return Err("native list did not scroll in both directions".into());
    }
    write_record(file, &json!({"event":"sorted_scrolled","window":scrolled}))?;
    // SAFETY: ordinary close persists only this fixture's independent preferences.
    unsafe {
        SendMessageW(window, WM_CLOSE, None, None);
    }
    let saved = ProcessDetailsSettings::load(root)?;
    if saved.width != 640 || saved.height != 360 || saved.sort != ProcessSort::Name {
        return Err("independent details size/sort were not saved".into());
    }
    fs::copy(
        root.join("process-details.json"),
        evidence.join("preferences-before-recreate.json"),
    )?;
    drop(view);
    // No query DPI guard is alive here: production creation receives the original caller context.
    // SAFETY: read-only lifetime check before the new factory could reuse the HWND value.
    if unsafe { IsWindow(Some(window)) }.as_bool() {
        return Err("details HWND was not destroyed before recreation".into());
    }
    let reopened = ProcessDetailsWindow::create(owner, root.to_path_buf(), model, monitor)?;
    reopened.show();
    super::pump(&reopened, Duration::from_millis(300));
    let restored_window = owned_window()?;
    let restored = observe(restored_window)?;
    let restored_dpi = restored["dpi"].as_i64().ok_or("missing restored DPI")?;
    let restored_bounds = restored["bounds"]
        .as_array()
        .ok_or("missing restored bounds")?;
    if restored_bounds[2].as_i64().unwrap_or(0) - restored_bounds[0].as_i64().unwrap_or(0)
        != 640 * restored_dpi / 96
        || restored_bounds[3].as_i64().unwrap_or(0) - restored_bounds[1].as_i64().unwrap_or(0)
            != 360 * restored_dpi / 96
    {
        return Err("fresh details HWND did not restore logical dimensions".into());
    }
    // SAFETY: read the actual restored native header sort flag, not only the saved JSON.
    let header_format = unsafe {
        let list = GetDlgItem(Some(restored_window), 2800)?;
        let header = HWND(SendMessageW(list, LVM_GETHEADER, None, None).0 as *mut _);
        let mut item = HDITEMW {
            mask: HDI_FORMAT,
            ..Default::default()
        };
        SendMessageW(
            header,
            HDM_GETITEMW,
            Some(WPARAM(0)),
            Some(LPARAM((&raw mut item) as isize)),
        );
        item.fmt.0
    };
    let expected_arrow = if saved.descending { 0x0200 } else { 0x0400 };
    if header_format & 0x0600 != expected_arrow {
        return Err("fresh details HWND did not restore the saved native sort direction".into());
    }
    write_record(
        file,
        &json!({"event":"fresh_window_restored","saved":saved,"header_format":header_format,"window":restored}),
    )?;
    // SAFETY: normal close of the recreated fixture window; no production collection action.
    unsafe {
        SendMessageW(restored_window, WM_CLOSE, None, None);
    }
    if ProcessDetailsSettings::load(root)? != saved {
        return Err("recreated details preferences changed unexpectedly".into());
    }
    fs::copy(
        root.join("process-details.json"),
        evidence.join("preferences-after-recreate.json"),
    )?;
    drop(reopened);
    Ok(())
}

#[allow(
    clippy::too_many_arguments,
    reason = "the fixture retains explicit ownership of its window, model, controller and evidence root"
)]
pub fn run(
    evidence: &Path,
    root: &Path,
    owner: HWND,
    view: ProcessDetailsWindow,
    model: Rc<RefCell<ProcessDetailsModel>>,
    monitor: ProcessMonitorHandle,
    seconds: u64,
) -> Result<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(evidence.join("manual-dpi.jsonl"))?;
    let window = owned_window()?;
    let started = Instant::now();
    write_record(
        &mut file,
        &json!({"event":"manual_ready","pid":std::process::id(),"build":BUILD_ID,"hwnd":window.0 as usize,"deadline_seconds":seconds,"started_unix_ms":SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis(),"synthetic_rows":true,"system_scaling_changed_by_helper":false,"window_creation_awareness_overridden_by_helper":false,"preferences_retained":root}),
    )?;
    fs::write(evidence.join("stage.txt"), "manual-dpi-ready")?;
    let mut transition = Transition::default();
    let mut result = (|| -> Result<()> {
        while started.elapsed() < Duration::from_secs(seconds) {
            super::pump(&view, Duration::from_millis(250));
            if owned_window()? != window {
                return Err("owned details HWND changed during the transition".into());
            }
            let observation = observe(window)?;
            let elapsed_ms = u64::try_from(started.elapsed().as_millis())?;
            transition.observe(
                elapsed_ms,
                u64::try_from(window.0 as usize)?,
                u32::try_from(observation["dpi"].as_u64().unwrap_or(0))?,
                observation["per_monitor_v2"].as_bool() == Some(true),
                observation["visible"].as_bool() == Some(true),
            );
            write_record(
                &mut file,
                &json!({"event":"native_window_observation","elapsed_ms":elapsed_ms,"window":observation}),
            )?;
            if observation["per_monitor_v2"].as_bool() != Some(true)
                || observation["visible"].as_bool() != Some(true)
                || observation["children"].as_array().is_none_or(|children| {
                    children
                        .iter()
                        .any(|child| child["per_monitor_v2"].as_bool() != Some(true))
                })
            {
                return Err("production details/children must be visible and per-monitor-v2 aware before manual scaling".into());
            }
        }
        transition.finish()?;
        Ok(())
    })();
    let transition_observed = result.is_ok();
    if result.is_err() {
        // SAFETY: ordinary close saves only the explicit fixture preferences; Drop destroys the HWND.
        unsafe {
            SendMessageW(window, WM_CLOSE, None, None);
        }
        drop(view);
    } else {
        result = round_trip(evidence, root, owner, view, model, monitor, &mut file);
    }
    write_record(
        &mut file,
        &json!({"event":"manual_end","passed":result.is_ok(),"reason":result.as_ref().err().map(ToString::to_string),"elapsed_ms":started.elapsed().as_millis(),"actual_120_to_144_observed":transition_observed,"preferences_retained":true,"synthetic_rows":true}),
    )?;
    file.sync_all()?;
    fs::write(
        evidence.join("stage.txt"),
        if result.is_ok() {
            "manual-dpi-complete"
        } else {
            "manual-dpi-unverified"
        },
    )?;
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use traffic_monitor_rs::process_monitor::{
        CaptureState, ProcessIdentity, ProcessMonitorController, ProcessSnapshot, ProcessTraffic,
    };
    use windows::{
        Win32::{
            System::StationsAndDesktops::{
                CreateDesktopW, DESKTOP_CONTROL_FLAGS, SetThreadDesktop,
            },
            UI::{
                HiDpi::DPI_AWARENESS_CONTEXT_UNAWARE,
                WindowsAndMessaging::{
                    CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_OVERLAPPEDWINDOW,
                },
            },
        },
        core::PCWSTR,
    };

    #[test]
    #[ignore = "explicit private-desktop tooling preflight; no real system DPI transition is performed"]
    fn private_preflight_observes_production_awareness_and_recreates_saved_preferences() {
        if std::env::var_os("TM_DETAILS_DPI_PREFLIGHT_CHILD").is_none() {
            let output=std::process::Command::new(std::env::current_exe().unwrap()).args(["--ignored","--exact","manual::tests::private_preflight_observes_production_awareness_and_recreates_saved_preferences","--nocapture","--test-threads=1"]).env("TM_DETAILS_DPI_PREFLIGHT_CHILD","1").output().unwrap();
            assert!(
                output.status.success(),
                "{}\n{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            print!("{}", String::from_utf8_lossy(&output.stdout));
            return;
        }
        let evidence = std::path::PathBuf::from(format!(
            "E:/RIIR/TrafficMonitor-rs-notes/dpi-tooling-private-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_millis()
        ));
        fs::create_dir(&evidence).unwrap();
        let root = evidence.join("independent-preferences");
        fs::create_dir(&root).unwrap();
        let monitor = ProcessMonitorController::start();
        let model = Rc::new(RefCell::new(ProcessDetailsModel::default()));
        let sample = ProcessSnapshot {
            session_id: 11,
            sequence: 1,
            interval_ns: 1_000_000_000,
            state: CaptureState::Available,
            processes: (0..600)
                .map(|index| ProcessTraffic {
                    identity: ProcessIdentity {
                        pid: index + 1,
                        started_at_100ns: Some(134_050_000_000_000_000 + u64::from(index)),
                        name: format!("synthetic-{index:03}.exe"),
                    },
                    upload_bytes: u64::from(index),
                    download_bytes: 1,
                })
                .collect(),
            ..ProcessSnapshot::idle()
        };
        model.borrow_mut().update(Some(&sample));
        // SAFETY: this one-shot child creates all HWNDs on an invisible private desktop;
        // it never switches the input desktop or enables collection. Process exit releases the desktop.
        unsafe {
            let name: Vec<_> = format!("TrafficMonitor.DpiTooling.{}", std::process::id())
                .encode_utf16()
                .chain(Some(0))
                .collect();
            let desktop = CreateDesktopW(
                PCWSTR(name.as_ptr()),
                None,
                None,
                DESKTOP_CONTROL_FLAGS(0),
                0x01ff,
                None,
            )
            .unwrap();
            SetThreadDesktop(desktop).unwrap();
            let previous = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_UNAWARE);
            assert!(!previous.0.is_null());
            let owner = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                w!("private manual-DPI preflight"),
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                800,
                600,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            let view = ProcessDetailsWindow::create(
                owner,
                root.clone(),
                Rc::clone(&model),
                monitor.handle(),
            )
            .unwrap();
            view.show();
            let initial = observe(owned_window().unwrap()).unwrap();
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(evidence.join("private-preflight.jsonl"))
                .unwrap();
            write_record(&mut file,&json!({"event":"private_preflight","private_desktop":true,"actual_120_to_144_observed":false,"system_scaling_changed":false,"window_creation_override_by_fixture":"explicitly unaware caller","window":initial})).unwrap();
            assert_eq!(
                initial["per_monitor_v2"], true,
                "production window remains unaware: {initial}"
            );
            round_trip(
                &evidence,
                &root,
                owner,
                view,
                model,
                monitor.handle(),
                &mut file,
            )
            .unwrap();
            write_record(&mut file,&json!({"event":"private_preflight_complete","passed":true,"actual_120_to_144_observed":false})).unwrap();
            DestroyWindow(owner).unwrap();
            SetThreadDpiAwarenessContext(previous);
        }
        drop(monitor);
        println!("private evidence={}", evidence.display());
    }
}
