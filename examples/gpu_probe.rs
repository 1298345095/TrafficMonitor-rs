//! Bounded ordinary-user hardware evidence. No window, service, settings or original data writes.
#![allow(
    unsafe_code,
    reason = "owned D3D11 resources used only by this six-second probe"
)]
use std::{
    thread,
    time::{Duration, Instant},
};
use traffic_monitor_rs::monitor::{Reading, SystemGpuCounters};
use windows::{
    Win32::{
        Foundation::HMODULE,
        Graphics::{
            Direct3D::D3D_DRIVER_TYPE_HARDWARE,
            Direct3D11::{
                D3D11_BIND_RENDER_TARGET, D3D11_CREATE_DEVICE_FLAG, D3D11_SDK_VERSION,
                D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT, D3D11CreateDevice, ID3D11Device,
            },
            Dxgi::{
                Common::{DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_SAMPLE_DESC},
                IDXGIDevice,
            },
        },
    },
    core::Interface,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut source = SystemGpuCounters::new();
    // SAFETY: read-only effective token membership check without pointer parameters.
    let effective_admin = unsafe { windows::Win32::UI::Shell::IsUserAnAdmin() }.as_bool();
    println!(
        "{}",
        serde_json::json!({"phase":"environment", "effective_admin": effective_admin, "pid": std::process::id()})
    );
    record(&mut source, "prime");
    for _ in 0..3 {
        thread::sleep(Duration::from_secs(1));
        record(&mut source, "baseline");
    }
    if std::env::args().any(|arg| arg == "--recovery-only") {
        thread::sleep(Duration::from_secs(6));
        record(&mut source, "interrupted_interval");
        thread::sleep(Duration::from_secs(1));
        record(&mut source, "interval_recovered");
        return Ok(());
    }
    let load = thread::spawn(load);
    for _ in 0..7 {
        thread::sleep(Duration::from_secs(1));
        record(&mut source, "bounded_load");
    }
    load.join()
        .expect("probe load thread")
        .map_err(std::io::Error::other)?;
    source.reset();
    record(&mut source, "reset");
    thread::sleep(Duration::from_secs(1));
    record(&mut source, "recovered");
    Ok(())
}

fn record(source: &mut SystemGpuCounters, phase: &str) {
    let counters = source.sample();
    let values: Vec<_> = std::iter::once(None).chain(counters.devices.iter().map(Some)).map(|selected| {
        let snapshot = counters.snapshot_for_device(selected.map(|d| d.key.as_str()), selected.map(|d| d.id.as_str()));
        let reading = match &snapshot.percent { Reading::Available(value) => serde_json::json!({"available_percent":value}), Reading::Sampling => serde_json::json!({"sampling":true}), Reading::Unavailable(error) => serde_json::json!({"unavailable":error.message,"windows_error":error.windows_error}) };
        serde_json::json!({"device":selected.map(|d| &d.key),"current_luid":selected.map(|d| &d.id),"reading":reading,"status":snapshot.status_text()})
    }).collect();
    println!(
        "{}",
        serde_json::json!({"phase":phase,"devices":counters.devices.iter().map(|d| serde_json::json!({"id":d.id,"descriptor":d.key,"name":d.name})).collect::<Vec<_>>(),"readings":values})
    );
}

fn load() -> Result<(), String> {
    (|| -> windows::core::Result<()> {
        let (mut device, mut context) = (None, None);
        // SAFETY: creates owned hardware device/context into distinct writable outputs.
        unsafe { D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_FLAG::default(), None, D3D11_SDK_VERSION, Some(&raw mut device), None, Some(&raw mut context)) }?;
        let device: ID3D11Device = device.expect("successful device creation");
        let context = context.expect("successful context creation");
        let dxgi: IDXGIDevice = device.cast()?;
        // SAFETY: live device and adapter return copied descriptors.
        let desc = unsafe { dxgi.GetAdapter()?.GetDesc()? };
        println!("{}", serde_json::json!({"phase":"load_started","description":String::from_utf16_lossy(&desc.Description).trim_end_matches('\0'),"seconds":6,"texture_size":2048}));
        let desc = D3D11_TEXTURE2D_DESC { Width:2048, Height:2048, MipLevels:1, ArraySize:1, Format:DXGI_FORMAT_R8G8B8A8_UNORM, SampleDesc:DXGI_SAMPLE_DESC { Count:1, Quality:0 }, Usage:D3D11_USAGE_DEFAULT, BindFlags:D3D11_BIND_RENDER_TARGET.0 as u32, ..Default::default() };
        let (mut texture_a, mut texture_b) = (None, None);
        // SAFETY: valid descriptors and writable outputs; no initial data pointer.
        unsafe { device.CreateTexture2D(&raw const desc, None, Some(&raw mut texture_a))?; device.CreateTexture2D(&raw const desc, None, Some(&raw mut texture_b))?; }
        let (a,b) = (texture_a.expect("texture A"), texture_b.expect("texture B"));
        let mut view = None;
        // SAFETY: compatible owned texture and writable view output.
        unsafe { device.CreateRenderTargetView(&a, None, Some(&raw mut view)) }?;
        let view = view.expect("render view");
        let start = Instant::now();
        let mut batches = 0_u32;
        while start.elapsed() < Duration::from_secs(6) {
            // SAFETY: this thread exclusively owns context and resources of identical descriptors.
            unsafe { context.ClearRenderTargetView(&view, &[0.25,0.5,0.75,1.0]); for _ in 0..16 { context.CopyResource(&b,&a); context.CopyResource(&a,&b); } context.Flush(); }
            batches += 1;
            thread::sleep(Duration::from_millis(5));
        }
        println!("{}",serde_json::json!({"phase":"load_finished","batches":batches,"elapsed_ms":start.elapsed().as_millis()}));
        Ok(())
    })().map_err(|error| error.to_string())
}
