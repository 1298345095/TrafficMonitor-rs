use super::*;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use windows::Win32::{
    Foundation::{HINSTANCE, LRESULT},
    System::{LibraryLoader::GetModuleHandleW, Threading::GetCurrentThreadId},
    UI::WindowsAndMessaging::{
        CREATESTRUCTW, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
        GWLP_USERDATA, GetMessageW, GetWindowLongPtrW, MSG, PM_REMOVE, PeekMessageW, PostMessageW,
        PostQuitMessage, PostThreadMessageW, RegisterClassW, SetWindowLongPtrW, UnregisterClassW,
        WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP, WM_NCCREATE, WNDCLASSW,
    },
};

const CLIENT_CLASS: PCWSTR = w!("TrafficMonitor.LayoutRelease.Client.Test");
const SERVER_CLASS: PCWSTR = w!("TrafficMonitor.LayoutRelease.Server.Test");
const FINISH_DETACH: u32 = WM_APP + 10;
const SENT_CALLBACK: u32 = WM_APP + 11;
const POSTED_COMMAND: u32 = WM_APP + 12;
const CALLBACK_DELAY: Duration = Duration::from_millis(100);
const CALLBACK_TIMEOUT_MS: u32 = 1000;

unsafe extern "system" fn receiver(window: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // SAFETY: the test retains the AtomicBool until both same-process windows have closed.
    unsafe {
        if message == WM_NCCREATE {
            let create = &*(lp.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(window, GWLP_USERDATA, create.lpCreateParams as isize);
        }
        if message == SENT_CALLBACK {
            let flag = GetWindowLongPtrW(window, GWLP_USERDATA) as *const AtomicBool;
            (*flag).store(true, Ordering::Release);
            return LRESULT(1);
        }
        DefWindowProcW(window, message, wp, lp)
    }
}

unsafe extern "system" fn mailbox(window: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // SAFETY: only this test sends the fixed WM_COPYDATA command; userdata is a retained HWND.
    unsafe {
        if message == WM_NCCREATE {
            let create = &*(lp.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(window, GWLP_USERDATA, create.lpCreateParams as isize);
        }
        if message == WM_COPYDATA {
            let data = &*(lp.0 as *const COPYDATASTRUCT);
            let command = &*data.lpData.cast::<Command>();
            if data.dwData == protocol::COPY_DATA_TAG
                && command.operation == protocol::RELEASE_TASKBAR
            {
                PostMessageW(Some(window), FINISH_DETACH, WPARAM(0), LPARAM(0)).unwrap();
                return LRESULT(protocol::RELEASED_LAST_TASKBAR.cast_signed());
            }
        }
        if message == FINISH_DETACH {
            // Deliver after the original synchronous DETACH reply has returned to release().
            std::thread::sleep(CALLBACK_DELAY);
            let client = HWND(GetWindowLongPtrW(window, GWLP_USERDATA) as *mut _);
            let _ = SendMessageTimeoutW(
                client,
                SENT_CALLBACK,
                WPARAM(0),
                LPARAM(0),
                SMTO_ABORTIFHUNG,
                CALLBACK_TIMEOUT_MS,
                None,
            );
            DestroyWindow(window).unwrap();
            PostQuitMessage(0);
            return LRESULT(0);
        }
        DefWindowProcW(window, message, wp, lp)
    }
}

#[test]
fn release_dispatches_sent_callbacks_without_consuming_posted_commands() {
    let acknowledged = Arc::new(AtomicBool::new(false));
    // SAFETY: invisible message windows are created, pumped, and destroyed on their owning threads.
    unsafe {
        let instance = HINSTANCE(GetModuleHandleW(None).unwrap().0);
        for (name, procedure) in [(CLIENT_CLASS, receiver as _), (SERVER_CLASS, mailbox as _)] {
            assert_ne!(
                RegisterClassW(&WNDCLASSW {
                    hInstance: instance,
                    lpszClassName: name,
                    lpfnWndProc: Some(procedure),
                    ..Default::default()
                }),
                0
            );
        }
        let client = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            CLIENT_CLASS,
            None,
            WINDOW_STYLE::default(),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            Some(instance),
            Some(Arc::as_ptr(&acknowledged).cast()),
        )
        .unwrap();
        let (sender, ready) = mpsc::channel();
        let client_address = client.0 as usize;
        let instance_address = instance.0 as usize;
        let worker = std::thread::spawn(move || {
            let window = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                SERVER_CLASS,
                None,
                WINDOW_STYLE::default(),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                Some(HINSTANCE(instance_address as *mut _)),
                Some(client_address as *const _),
            )
            .unwrap();
            sender.send(window.0 as isize).unwrap();
            let mut message = MSG::default();
            while GetMessageW(&raw mut message, None, 0, 0).as_bool() {
                DispatchMessageW(&raw const message);
            }
        });
        let mailbox = ready.recv().unwrap();
        PostThreadMessageW(GetCurrentThreadId(), POSTED_COMMAND, WPARAM(0), LPARAM(0)).unwrap();
        let result = Connection {
            mailbox,
            root: 0,
            process_id: std::process::id(),
        }
        .release();
        worker.join().unwrap();
        let mut posted = MSG::default();
        let command_retained = PeekMessageW(
            &raw mut posted,
            None,
            POSTED_COMMAND,
            POSTED_COMMAND,
            PM_REMOVE,
        )
        .as_bool();
        DestroyWindow(client).unwrap();
        UnregisterClassW(CLIENT_CLASS, Some(instance)).unwrap();
        UnregisterClassW(SERVER_CLASS, Some(instance)).unwrap();
        assert!(result.is_ok(), "{result:?}");
        assert!(
            acknowledged.load(Ordering::Acquire),
            "mailbox teardown timed out waiting for a synchronous callback to the releasing UI thread"
        );
        assert!(
            command_retained,
            "release consumed a posted controller command"
        );
    }
}
