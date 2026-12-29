//! Windows Graphics Capture probe. Only accepts a dedicated synthetic test window.
use std::io::{self, Write};
use windows_capture::{
    capture::{Context, GraphicsCaptureApiHandler},
    frame::Frame,
    graphics_capture_api::InternalCaptureControl,
    monitor::Monitor,
    settings::{
        ColorFormat, CursorCaptureSettings, DirtyRegionSettings, DrawBorderSettings,
        MinimumUpdateIntervalSettings, SecondaryWindowSettings, Settings,
    },
    window::Window,
};

type Error = Box<dyn std::error::Error + Send + Sync>;

struct Probe {
    buffer: Vec<u8>,
    origin: Option<i64>,
    last: i64,
}

impl GraphicsCaptureApiHandler for Probe {
    type Flags = ();
    type Error = Error;
    fn new(_: Context<()>) -> Result<Self, Error> {
        Ok(Self {
            buffer: Vec::new(),
            origin: None,
            last: -100,
        })
    }

    fn on_frame_arrived(
        &mut self,
        frame: &mut Frame,
        control: InternalCaptureControl,
    ) -> Result<(), Error> {
        let ticks = frame.timestamp()?.Duration;
        let ms = (ticks - *self.origin.get_or_insert(ticks)) / 10_000;
        if ms >= 6000 {
            control.stop();
            return Ok(());
        }
        // Two scheduled pauses. Never map or transfer frames from these intervals.
        if (1000..2000).contains(&ms) || (3500..4500).contains(&ms) {
            return Ok(());
        }
        if ms - self.last < 80 {
            return Ok(());
        }
        if frame.width() != 640 || frame.height() != 360 {
            return Err("fixture resized".into());
        }
        let mapped = frame.buffer()?;
        let rgba = mapped.as_nopadding_buffer(&mut self.buffer);
        if rgba.len() != 640 * 360 * 4 {
            return Err("unexpected frame buffer".into());
        }
        let mut out = io::stdout().lock();
        out.write_all(&ms.to_le_bytes())?;
        // A video clock marker at the first half-second after resume. The
        // verifier independently generates a tone from the audio sample clock.
        if (4500..5000).contains(&ms) {
            let mut marked = rgba.to_vec();
            for row in marked.chunks_exact_mut(640 * 4).take(40) {
                for pixel in row.chunks_exact_mut(4).take(40) {
                    pixel.copy_from_slice(&[0, 255, 0, 255]);
                }
            }
            out.write_all(&marked)?;
        } else {
            out.write_all(rgba)?;
        }
        self.last = ms;
        Ok(())
    }
}

fn main() -> Result<(), Error> {
    let mut args = std::env::args().skip(1);
    let pid = args.next().ok_or("missing fixture pid")?.parse::<u32>()?;
    let nonce = args.next().ok_or("missing fixture id")?;
    if nonce.len() != 32 || !nonce.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("invalid id".into());
    }
    let window = Window::from_name(&format!("ThreadDeck fixture {nonce}"))?;
    if window.process_id()? != pid {
        return Err("fixture no longer available".into());
    }
    eprintln!(
        "Displays: {}. Capturing the test window only.",
        Monitor::enumerate()?.len()
    );
    Probe::start(Settings::new(
        window,
        CursorCaptureSettings::Default,
        DrawBorderSettings::Default,
        SecondaryWindowSettings::Default,
        MinimumUpdateIntervalSettings::Default,
        DirtyRegionSettings::Default,
        ColorFormat::Rgba8,
        (),
    ))?;
    Ok(())
}
