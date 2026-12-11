use crate::State;
use rune::{Waker, compose::{Compositor, DeviceKey, Frame}, wgpu};
use serde::Serialize;
use std::sync::Mutex;

#[derive(Serialize)]
pub struct Report {
    pub process_id: u32,
    pub adapter: String,
    pub backend: String,
    pub device_type: String,
    pub hardware: bool,
    pub driver: String,
}

static REPORT: Mutex<Option<Report>> = Mutex::new(None);
static WAKER: Mutex<Option<Waker>> = Mutex::new(None);

pub fn set_waker(waker: Waker) { *WAKER.lock().expect("GPU waker lock") = Some(waker); }
pub fn take() -> Option<Report> { REPORT.lock().expect("GPU report lock").take() }

#[derive(Default)]
pub struct Probe { device: Option<DeviceKey> }

impl Compositor<State> for Probe {
    fn render(&mut self, frame: &mut Frame<'_, State>) {
        let key = frame.device_key();
        if self.device != Some(key) {
            if let Some(adapter) = frame.adapter() {
                self.device = Some(key);
                let info = adapter.get_info();
                let report = Report {
                    process_id: std::process::id(),
                    adapter: info.name,
                    backend: format!("{:?}", info.backend),
                    device_type: format!("{:?}", info.device_type),
                    hardware: matches!(info.device_type, wgpu::DeviceType::DiscreteGpu | wgpu::DeviceType::IntegratedGpu),
                    driver: format!("{} {}", info.driver, info.driver_info).trim().into(),
                };
                eprintln!("Renderer: {} · {} · {} · hardware={}", report.adapter, report.backend, report.device_type, report.hardware);
                if let Some(path) = std::env::var_os("THREADDECK_RUNE_GPU_REPORT") {
                    let result = serde_json::to_vec_pretty(&report).map_err(std::io::Error::other)
                        .and_then(|data| std::fs::write(path, data));
                    if let Err(error) = result { eprintln!("Could not write requested GPU report: {error}"); }
                }
                if std::env::args().any(|arg| arg == "--require-hardware") && !report.hardware {
                    eprintln!("Hardware rendering required: refusing software renderer.");
                    std::process::exit(2);
                }
                *REPORT.lock().expect("GPU report lock") = Some(report);
                if let Some(wake) = WAKER.lock().expect("GPU waker lock").as_ref() { wake(); }
            }
        }
        frame.draw_ui();
    }
}
