//! One bounded, read-only SSE transport per local backend port and process.
//! Subscribers own the connection; the worker holds only Weak, so closing the
//! last window stops it. Explicit refreshes and HTTP fallback share the worker.
use crate::client::{self, Snapshot};
use rune::Waker;
use std::{collections::HashMap, io::{Read, Write}, net::{SocketAddr, TcpStream}, sync::{Arc, Mutex, OnceLock, Weak}, time::{Duration, Instant}};
const LIMIT: usize = 8 * 1024 * 1024;
#[derive(Default)] struct Published {
    sequence: u64, value: Option<Result<Snapshot, String>>, good: Option<Snapshot>, requested: u64, completed: u64, started: bool,
}
struct Transport { port: u16, state: Mutex<Published>, wakers: Mutex<HashMap<u64, Waker>>, next_subscriber: Mutex<u64> }
static TRANSPORTS: OnceLock<Mutex<HashMap<u16, Weak<Transport>>>> = OnceLock::new();
pub struct Subscription { transport: Option<Arc<Transport>>, subscriber: u64, seen: u64, waiting: u64 }
impl Subscription {
    pub fn new(port: u16, disabled: bool) -> Self {
        if disabled { return Self { transport: None, subscriber: 0, seen: 0, waiting: 0 }; }
        let mut transports = TRANSPORTS.get_or_init(Default::default).lock().unwrap(); transports.retain(|_, value| value.strong_count() > 0);
        let transport = transports.get(&port).and_then(Weak::upgrade).unwrap_or_else(|| {
            let transport = Arc::new(Transport { port, state: Default::default(), wakers: Default::default(), next_subscriber: Mutex::new(0) });
            transports.insert(port, Arc::downgrade(&transport)); transport
        });
        let subscriber = { let mut next = transport.next_subscriber.lock().unwrap(); *next += 1; *next };
        Self { transport: Some(transport), subscriber, seen: 0, waiting: 0 }
    }
    pub fn set_waker(&mut self, waker: Waker) { if let Some(transport) = &self.transport { transport.wakers.lock().unwrap().insert(self.subscriber, waker); } }
    pub fn connect(&mut self) {
        let Some(transport) = &self.transport else { return; };
        let start = { let mut state = transport.state.lock().unwrap(); if state.started { false } else { state.started = true; state.requested = 1; true } };
        if start { let weak = Arc::downgrade(transport); std::thread::spawn(move || run(weak)); }
        let state = transport.state.lock().unwrap(); if state.value.is_none() { self.waiting = state.requested; }
    }
    pub fn request(&mut self) {
        self.connect(); let Some(transport) = &self.transport else { return; };
        let mut state = transport.state.lock().unwrap(); if state.requested == state.completed { state.requested += 1; } self.waiting = state.requested;
    }
    pub fn busy(&self) -> bool { self.transport.as_ref().is_some_and(|t| t.state.lock().unwrap().completed < self.waiting) }
    pub fn take(&mut self) -> Option<Result<Snapshot, String>> {
        let transport = self.transport.as_ref()?; let state = transport.state.lock().unwrap();
        if state.sequence == self.seen { return None; } self.seen = state.sequence; state.value.clone()
    }
    pub fn cached(&self) -> Option<Snapshot> { self.transport.as_ref()?.state.lock().unwrap().good.clone() }
}
impl Drop for Subscription { fn drop(&mut self) { if let Some(transport) = &self.transport { transport.wakers.lock().unwrap().remove(&self.subscriber); } } }
fn publish(weak: &Weak<Transport>, value: Result<Snapshot, String>, completed: Option<u64>) {
    let Some(transport) = weak.upgrade() else { return; };
    { let mut state = transport.state.lock().unwrap(); if let Ok(snapshot) = &value { state.good = Some(snapshot.clone()); }
        state.sequence += 1; state.value = Some(value); if let Some(completed) = completed { state.completed = state.completed.max(completed); } }
    let wakers: Vec<_> = transport.wakers.lock().unwrap().values().cloned().collect();
    for waker in wakers { waker(); }
}

#[derive(Default)] struct Events { pending: Vec<u8>, event: String, data: String }
impl Events {
    fn feed(&mut self, bytes: &[u8]) -> Result<Vec<Snapshot>, String> {
        if self.pending.len() + self.data.len() + bytes.len() > LIMIT { return Err("Live snapshot event exceeds the safety limit".into()); }
        self.pending.extend_from_slice(bytes); let mut snapshots = vec![];
        while let Some(end) = self.pending.iter().position(|b| *b == b'\n') {
            let mut line: Vec<_> = self.pending.drain(..=end).collect(); line.pop(); if line.last() == Some(&b'\r') { line.pop(); }
            let line = std::str::from_utf8(&line).map_err(|_| "Live event is not UTF-8")?;
            if line.is_empty() {
                if self.event == "snapshot" && !self.data.is_empty() { snapshots.push(serde_json::from_str(self.data.trim_end_matches('\n')).map_err(|e| format!("Invalid live snapshot: {e}"))?); }
                self.event.clear(); self.data.clear();
            } else if !line.starts_with(':') {
                let (field, value) = line.split_once(':').unwrap_or((line, "")); let value = value.strip_prefix(' ').unwrap_or(value);
                match field { "event" => self.event = value.into(), "data" => { self.data.push_str(value); self.data.push('\n'); }, _ => {} }
            }
        }
        Ok(snapshots)
    }
}
struct Stream { socket: TcpStream, pending: Vec<u8>, headers: bool, chunked: bool, chunk: Option<usize>, events: Events, last_byte: Instant, ended: bool }
impl Stream {
    fn open(port: u16) -> Result<Self, String> {
        let socket = TcpStream::connect_timeout(&SocketAddr::from(([127,0,0,1], port)), Duration::from_millis(1500)).map_err(|e| e.to_string())?;
        socket.set_read_timeout(Some(Duration::from_millis(250))).map_err(|e| e.to_string())?;
        socket.set_write_timeout(Some(Duration::from_secs(1))).map_err(|e| e.to_string())?;
        let mut stream = Self { socket, pending: vec![], headers: false, chunked: false, chunk: None, events: Default::default(), last_byte: Instant::now(), ended: false };
        write!(stream.socket, "GET /api/events HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAccept: text/event-stream\r\nConnection: close\r\n\r\n").map_err(|e| e.to_string())?; Ok(stream)
    }
    fn read(&mut self) -> Result<Vec<Snapshot>, String> {
        if self.ended { return Err("Live response ended".into()); }
        let mut bytes = [0; 16384];
        match self.socket.read(&mut bytes) {
            Ok(0) => return Err("Live snapshot connection closed".into()),
            Ok(count) => { self.last_byte = Instant::now(); self.pending.extend_from_slice(&bytes[..count]); },
            Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {
                if self.last_byte.elapsed() > Duration::from_secs(if self.headers { 45 } else { 4 }) { return Err("Live snapshot connection timed out".into()); } return Ok(vec![]);
            },
            Err(e) => return Err(e.to_string())
        }
        if self.pending.len() > LIMIT { return Err("Live response exceeds the safety limit".into()); }
        if !self.headers {
            let Some(end) = self.pending.windows(4).position(|b| b == b"\r\n\r\n") else {
                if self.pending.len() > 16384 { return Err("Live response headers exceed the safety limit".into()); } return Ok(vec![]);
            };
            let headers = std::str::from_utf8(&self.pending[..end]).map_err(|_| "Invalid live response headers")?;
            if headers.lines().next().and_then(|line| line.split_whitespace().nth(1)) != Some("200") { return Err("Live snapshot endpoint unavailable; using HTTP reconciliation".into()); }
            let mut content_type = false;
            for line in headers.lines().skip(1) { if let Some((name,value)) = line.split_once(':') {
                if name.eq_ignore_ascii_case("content-type") { content_type = value.trim().split(';').next().is_some_and(|v| v.eq_ignore_ascii_case("text/event-stream")); }
                if name.eq_ignore_ascii_case("transfer-encoding") { if !value.trim().eq_ignore_ascii_case("chunked") { return Err("Unsupported live transfer encoding".into()); } self.chunked = true; }
                if name.eq_ignore_ascii_case("content-encoding") && !value.trim().eq_ignore_ascii_case("identity") { return Err("Unsupported live content encoding".into()); }
            } }
            if !content_type { return Err("Invalid live snapshot content type".into()); } self.pending.drain(..end+4); self.headers = true;
        }
        let mut snapshots = vec![];
        if !self.chunked { snapshots.extend(self.events.feed(&std::mem::take(&mut self.pending))?); }
        else { loop {
            if self.chunk.is_none() {
                let Some(end) = self.pending.windows(2).position(|b| b == b"\r\n") else { if self.pending.len() > 256 { return Err("Invalid live chunk header".into()); } break; };
                let size = std::str::from_utf8(&self.pending[..end]).map_err(|_| "Invalid live chunk size")?.split(';').next().unwrap_or("");
                let size = usize::from_str_radix(size.trim(), 16).map_err(|_| "Invalid live chunk size")?;
                if size == 0 { self.ended = true; break; } if size > LIMIT { return Err("Live chunk exceeds the safety limit".into()); }
                self.pending.drain(..end+2); self.chunk = Some(size);
            }
            let size = self.chunk.unwrap(); if self.pending.len() < size+2 { break; }
            if self.pending[size..size+2] != *b"\r\n" { return Err("Invalid live chunk terminator".into()); }
            snapshots.extend(self.events.feed(&self.pending[..size])?); self.pending.drain(..size+2); self.chunk = None;
        } }
        Ok(snapshots)
    }
}
fn run(weak: Weak<Transport>) {
    let Some(port) = weak.upgrade().map(|t| t.port) else { return; };
    let mut stream: Option<Stream> = None; let mut retry = Instant::now(); let mut reconcile = Instant::now(); let mut backoff = 2;
    loop {
        let Some((requested, completed)) = weak.upgrade().map(|t| { let s = t.state.lock().unwrap(); (s.requested, s.completed) }) else { break; };
        if requested > completed || (stream.is_none() && Instant::now() >= reconcile) {
            let result = client::get(port, "/api/snapshot").and_then(|value| serde_json::from_value(value).map_err(|e| e.to_string()));
            publish(&weak, result, Some(requested)); reconcile = Instant::now() + Duration::from_secs(10);
        }
        if weak.strong_count() == 0 { break; }
        if stream.is_none() && Instant::now() >= retry {
            match Stream::open(port) { Ok(next) => stream = Some(next), Err(_) => { retry = Instant::now() + Duration::from_secs(backoff); backoff = (backoff*2).min(30); } }
        }
        if let Some(active) = &mut stream {
            match active.read() {
                Ok(snapshots) => { for snapshot in snapshots { publish(&weak, Ok(snapshot), None); backoff = 2; } },
                Err(error) => {
                    if active.headers { publish(&weak, Err(error), None); reconcile = Instant::now(); }
                    stream = None; retry = Instant::now() + Duration::from_secs(backoff); backoff = (backoff*2).min(30);
                }
            }
        } else { std::thread::sleep(Duration::from_millis(100)); }
    }
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn sse_parser_accepts_fragmentation_crlf_comments_and_multiline_data_but_rejects_bad_snapshots() {
        let mut events = Events::default(); assert!(events.feed(b": heartbeat\r\nevent: snapshot\r\nda").unwrap().is_empty());
        let result = events.feed(b"ta: {\r\ndata: \"projects\":[]\r\ndata: }\r\n\r\n").unwrap(); assert_eq!(result.len(),1);
        assert!(events.feed(b"event: snapshot\ndata: broken\n\n").is_err());
        assert!(Events::default().feed(&vec![b'x';LIMIT+1]).is_err());
    }
    #[test] fn subscriptions_share_one_transport_and_release_subscriber_wakers() {
        let mut a = Subscription::new(53999,false); let b = Subscription::new(53999,false);
        assert!(Arc::ptr_eq(a.transport.as_ref().unwrap(),b.transport.as_ref().unwrap()));
        a.set_waker(Arc::new(|| {})); let weak = Arc::downgrade(a.transport.as_ref().unwrap()); drop(a);
        assert!(b.transport.as_ref().unwrap().wakers.lock().unwrap().is_empty()); drop(b); assert!(weak.upgrade().is_none());
    }
    #[test] fn chunked_stream_preserves_the_last_snapshot_before_the_terminal_chunk() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            socket.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
            // Stream::open formats the request with multiple writes. A single
            // read can leave inbound bytes unread; closing then sends TCP RST
            // and discards the fixture response instead of testing the decoder.
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") {
                let mut byte = [0]; socket.read_exact(&mut byte).unwrap(); request.push(byte[0]);
                assert!(request.len() <= 4096, "Fixture request headers too large");
            }
            let event = "event: snapshot\r\ndata: {\"projects\":[]}\r\n\r\n";
            let response = format!("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\r\n{:x};extension=yes\r\n{event}\r\n0\r\n\r\n",event.len());
            for part in response.as_bytes().chunks(3) { socket.write_all(part).unwrap(); }
        });
        let mut stream = Stream::open(port).unwrap(); let mut snapshots = vec![];
        for _ in 0..100 { match stream.read() { Ok(next) => snapshots.extend(next), Err(_) => break } }
        server.join().unwrap(); assert_eq!(snapshots.len(),1);
    }
}
