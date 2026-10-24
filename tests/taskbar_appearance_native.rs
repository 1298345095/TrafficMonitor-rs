#![allow(
    unsafe_code,
    reason = "GDI rendering fixture uses only its own memory bitmap"
)]
use traffic_monitor_rs::{
    display_settings::{DisplaySettings, MemoryUnit, MonitorItem, NetworkUnit},
    monitor::{BaseSnapshot, MemoryReading, NetworkSelection, Reading},
    taskbar::draw_preview,
    taskbar_appearance::{Appearance, GraphHistory, ThemeState},
};
use windows::Win32::{Foundation::RECT, Graphics::Gdi::*};
#[test]
fn native_frame_paints_graph_before_text_and_does_not_turn_missing_metrics_into_zero() {
    let display = DisplaySettings::new(
        vec![MonitorItem::Cpu],
        NetworkUnit::Kibibytes,
        MemoryUnit::Percent,
        1000,
    )
    .unwrap();
    let mut appearance = Appearance::default();
    appearance.colors.background = 0xff_ff_ff;
    appearance.colors.graph = 0x00_00_ff;
    appearance.graph.utilization = true;
    let mut snapshot = BaseSnapshot {
        interface_session_traffic: vec![],
        measured_traffic: None,
        network: Reading::Sampling,
        cpu_percent: Reading::Available(50.0),
        gpu: traffic_monitor_rs::monitor::GpuSnapshot::default(),
        disk: traffic_monitor_rs::monitor::DiskSnapshot::default(),
        cpu_frequency_ghz: Reading::Sampling,
        memory: MemoryReading::Unavailable { error_code: 0 },
        interfaces: vec![],
        selection: NetworkSelection::Automatic,
        effective_interfaces: vec![],
        interval: None,
    };
    // SAFETY: all objects are owned by this fixture; the selected bitmap is restored before delete.
    unsafe {
        let dc = CreateCompatibleDC(None);
        let bitmap = CreateBitmap(600, 80, 1, 32, None);
        assert!(!dc.is_invalid() && !bitmap.is_invalid());
        let previous = SelectObject(dc, bitmap.into());
        let bounds = RECT {
            left: 0,
            top: 0,
            right: 600,
            bottom: 80,
        };
        let first = appearance.content(
            display.content(Some(&snapshot)),
            Some(&snapshot),
            1,
            ThemeState::default(),
        );
        draw_preview(dc, bounds, 96, &first, &GraphHistory::default()).unwrap();
        assert_eq!(GetPixel(dc, 4, 4).0, 0x00_00_ff);
        snapshot.cpu_percent = Reading::Unavailable("fixture gap".into());
        let gap = appearance.content(
            display.content(Some(&snapshot)),
            Some(&snapshot),
            2,
            ThemeState::default(),
        );
        draw_preview(dc, bounds, 96, &gap, &GraphHistory::default()).unwrap();
        assert_eq!(GetPixel(dc, 4, 4).0, 0xff_ff_ff);
        assert_eq!(gap.taskbar_frame().unwrap().value(MonitorItem::Cpu), None);
        SelectObject(dc, previous);
        assert!(DeleteObject(bitmap.into()).as_bool());
        assert!(DeleteDC(dc).as_bool());
    }
}
