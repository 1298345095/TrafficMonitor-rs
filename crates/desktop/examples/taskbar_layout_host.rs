//! Invisible-desktop `WinUI` scene for validating the layout TAP before touching Explorer.
#![allow(unsafe_code)]
use windows::Win32::System::{
    StationsAndDesktops::{
        CreateDesktopW, DESKTOP_CONTROL_FLAGS, GetThreadDesktop, SetThreadDesktop,
    },
    Threading::GetCurrentThreadId,
};
use windows_reactor::{
    App, Border, Button, Color, Component, ComponentContext, Grid, GridLength, HorizontalAlignment,
    TextBlock, Thickness, View, ViewContext, WindowTheme, WindowVisuals,
};
use windows_strings::PCWSTR;

struct Host;

impl Component for Host {
    type Input = ();
    type Message = ();
    fn create((): &(), context: &ComponentContext<Self>) -> Self {
        let _ = context.run_window(|window| {
            println!("host_hwnd={}", window.as_raw() as usize);
        });
        Self
    }
    fn update(&mut self, (): (), _: &ComponentContext<Self>) {}
    fn view(&self, (): &(), context: &mut ViewContext<Self>) -> View {
        context.window_title("TrafficMonitor XAML layout isolation");
        context.window_visuals(
            WindowVisuals::new()
                .client_size(1000.0, 120.0)
                .theme(WindowTheme::Light),
        );
        let buttons = Grid::new()
            .automation_id("layout-test-buttons")
            .max_width(860.0)
            .margin(Thickness::new(0.0, 0.0, 140.0, 0.0))
            .horizontal_alignment(HorizontalAlignment::Left)
            .columns([GridLength::STAR; 11])
            .children(
                (0..11)
                    .map(|index| {
                        Button::new()
                            .grid_column(index)
                            .automation_id(format!("layout-test-button-{index}"))
                            .content(format!("Button {index}"))
                            .into()
                    })
                    .collect::<Vec<View>>(),
            );
        Grid::new()
            .automation_id("layout-test-background")
            .background(Color::rgb(240, 210, 230))
            .children((
                buttons,
                Border::new()
                    .width(140.0)
                    .horizontal_alignment(HorizontalAlignment::Right)
                    .automation_id("layout-test-notify")
                    .content(TextBlock::new().text("Notification area")),
            ))
            .into()
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let desktop_name = std::env::args_os().nth(1).expect("private desktop name");
    let name: Vec<_> = desktop_name
        .to_string_lossy()
        .encode_utf16()
        .chain(Some(0))
        .collect();
    // SAFETY: this fresh thread has no HWND or hook; the new desktop is never made interactive.
    unsafe {
        let _previous = GetThreadDesktop(GetCurrentThreadId())?;
        let desktop = CreateDesktopW(
            PCWSTR(name.as_ptr()),
            None,
            None,
            DESKTOP_CONTROL_FLAGS(0),
            0x1ff,
            None,
        )?;
        SetThreadDesktop(desktop)?;
    }
    App::run_component::<Host>(())?;
    Ok(())
}
