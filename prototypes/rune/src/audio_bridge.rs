//! Bounded, typed local media transport. Never carries URLs, paths or app actions.
use serde::{Deserialize, Serialize};
use std::io::{BufRead, Read, Write};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "lowercase", deny_unknown_fields)]
pub enum Command {
    Play, Pause, Seek { seconds: f64 }, Speed { value: f64 }, Volume { value: f64 },
    Start, TogglePause, Finish,
}
impl Command {
    pub fn valid(&self, recording: bool) -> bool {
        match self {
            Self::Start | Self::TogglePause | Self::Finish => recording,
            Self::Play | Self::Pause => !recording,
            Self::Seek { seconds } => !recording && seconds.is_finite() && (0.0..=86400.0).contains(seconds),
            Self::Speed { value } => !recording && [1.0, 1.5, 1.75, 2.0].contains(value),
            Self::Volume { value } => !recording && value.is_finite() && (0.0..=1.0).contains(value),
        }
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Snapshot {
    pub state: String, pub time: f64, pub duration: f64,
    pub peaks: Vec<f32>, pub error: Option<String>,
}
impl Snapshot {
    pub fn valid(&self) -> bool {
        ["ready", "loading", "playing", "paused", "ended", "failed", "idle", "starting", "recording", "finalizing", "transferring"].contains(&self.state.as_str())
            && self.time.is_finite() && (0.0..=86400.0).contains(&self.time)
            && self.duration.is_finite() && (0.0..=86400.0).contains(&self.duration)
            && self.peaks.len() <= 64 && self.peaks.iter().all(|n| n.is_finite() && (0.0..=1.0).contains(n))
            && self.error.as_ref().is_none_or(|e| e.len() <= 512)
    }
}
/// Keep only the latest telemetry; pausing must not disappear behind a full queue.
#[derive(Clone,Default)]
pub struct Updates(std::sync::Arc<std::sync::Mutex<Option<Snapshot>>>);
impl Updates {
    pub fn publish(&self,snapshot:Snapshot){if let Ok(mut slot)=self.0.lock(){*slot=Some(snapshot);}}
    pub fn take(&self)->Option<Snapshot>{self.0.lock().ok()?.take()}
}
pub fn read_block(reader: &mut impl Read, max: usize) -> Result<Vec<u8>, String> {
    let mut size = [0; 8]; reader.read_exact(&mut size).map_err(|e| e.to_string())?;
    let size = u64::from_le_bytes(size);
    if size == 0 || size > max as u64 { return Err("Invalid local media packet size".into()); }
    let mut bytes = vec![0; size as usize]; reader.read_exact(&mut bytes).map_err(|e| e.to_string())?;
    Ok(bytes)
}
pub fn write_snapshot(value: &Snapshot) -> Result<(), String> {
    if !value.valid() { return Err("Invalid local media state".into()); }
    let bytes = serde_json::to_vec(value).map_err(|e| e.to_string())?;
    let mut out = std::io::stdout().lock();
    out.write_all(&(bytes.len() as u64).to_le_bytes()).and_then(|_| out.write_all(&bytes)).and_then(|_| out.flush()).map_err(|e| e.to_string())
}
// A bounded line reader avoids allocating unbounded input even from a bad host.
pub fn read_command(reader: &mut impl std::io::BufRead, recording: bool) -> Result<Option<Command>, String> {
    let mut line = Vec::new();
    if reader.take(257).read_until(b'\n', &mut line).map_err(|e| e.to_string())? == 0 { return Ok(None); }
    if line.len() > 256 || !line.ends_with(b"\n") { return Err("Invalid media command size".into()); }
    let command: Command = serde_json::from_slice(&line).map_err(|e| e.to_string())?;
    // Serde's internally tagged unit variants can otherwise ignore extra fields.
    let value:serde_json::Value=serde_json::from_slice(&line).map_err(|e|e.to_string())?;
    let fields=match command{Command::Seek{..}|Command::Speed{..}|Command::Volume{..}=>2,_=>1};
    if value.as_object().is_none_or(|object|object.len()!=fields){return Err("Unexpected media command fields".into());}
    if !command.valid(recording) { return Err("Unsupported media command".into()); }
    Ok(Some(command))
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn commands_cannot_inject_scripts_or_cross_engine_boundaries() {
        for data in ["{\"command\":\"seek\",\"seconds\":-1}\n", "{\"command\":\"play\",\"url\":\"https://x\"}\n", "{\"command\":\"speed\",\"value\":99}\n"] {
            assert!(read_command(&mut data.as_bytes(), false).is_err());
        }
        assert!(read_command(&mut b"{\"command\":\"start\"}\n".as_slice(), false).is_err());
        assert!(read_command(&mut b"{\"command\":\"play\"}\n".as_slice(), true).is_err());
        assert!(read_command(&mut b"{\"command\":\"seek\",\"seconds\":12}\n".as_slice(), false).unwrap().is_some());
        assert!(read_command(&mut vec![b'x'; 300].as_slice(), false).is_err());
    }
    #[test] fn telemetry_is_bounded_and_never_fabricates_peaks() {
        let mut value = Snapshot { state: "recording".into(), ..Default::default() };
        assert!(value.valid()); value.peaks = vec![1.0; 65]; assert!(!value.valid());
        value.peaks.clear(); value.time = f64::NAN; assert!(!value.valid());
    }
    #[test] fn telemetry_keeps_the_final_pause_without_growing_a_queue() {
        let updates=Updates::default();
        for _ in 0..1000{updates.publish(Snapshot{state:"recording".into(),..Default::default()});}
        updates.publish(Snapshot{state:"paused".into(),..Default::default()});
        assert_eq!(updates.take().unwrap().state,"paused");assert!(updates.take().is_none());
    }
}
