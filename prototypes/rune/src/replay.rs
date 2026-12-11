use crate::client::Message;

pub const SOURCE: &str = include_str!("../workload.md");

pub fn stress_messages() -> Vec<Message> {
    (0..1000).map(|i| Message {
        id: format!("stress-{i:04}"), timestamp: format!("{i:06}"), attachments: vec![],
        author: if i % 3 == 0 { "You" } else { "ThreadDeck" }.into(), bot: i % 3 != 0,
        author_id: Some(if i % 3 == 0 { "fixture-human" } else { "fixture-assistant" }.into()), edited_at: None,
        rich: Default::default(),
        body: if i % 5 == 0 {
            format!("## Message {i}\n\nVariable-height Markdown from the quiet lagoon.\n\n```rust\nfn message_{i}() {{\n    println!(\"history stays virtualized\");\n}}\n```\n\nOnly visible rows should be built.")
        } else { format!("Synthetic message {i}. Select and copy this text, resize the window, and scroll through the long conversation.\n\n{}", "A little more text to vary row height. ".repeat(i % 4 + 1)) },
    }).collect()
}

pub struct Replay {
    pub messages: Vec<Message>,
    pub delivered: usize,
    pub updates: usize,
    pub elapsed: f64,
    pub rate: usize,
    pub running: bool,
    pub last_tick: Option<f64>,
    pub credit: f64,
    pub epoch: u64,
}

impl Replay {
    pub fn new() -> Self {
        Self { messages: vec![
            Message { id: "replay-user".into(), timestamp: "".into(), author: "You".into(), author_id: None, edited_at: None, attachments: vec![], rich: Default::default(),
                body: "Can we keep the same care and clarity in a native client? Show me how Markdown and code behave while text arrives.".into(), bot: false },
            Message { id: "replay-assistant".into(), timestamp: "".into(), author: "ThreadDeck".into(), author_id: None, edited_at: None, body: "".into(), bot: true, attachments: vec![], rich: Default::default() },
        ], delivered: 0, updates: 0, elapsed: 0.0, rate: 160, running: false, last_tick: None, credit: 0.0, epoch: 0 }
    }

    pub fn restart(&mut self) {
        let (rate, epoch) = (self.rate, self.epoch + 1);
        *self = Self::new();
        self.rate = rate;
        self.epoch = epoch;
        self.running = true;
    }

    pub fn tick(&mut self, now: f64) -> bool {
        let previous = self.last_tick.replace(now);
        if !self.running { return false; }
        let dt = previous.map_or(0.0, |previous| (now - previous).max(0.0));
        self.elapsed += dt;
        self.credit += dt * if self.rate == 8192 { 8192.0 } else { self.rate as f64 };
        let amount = if self.rate == 8192 {
            if self.credit >= 2048.0 { self.credit -= 2048.0; 2048 } else { 0 }
        } else {
            let count = self.credit.floor() as usize;
            self.credit -= count as f64;
            count
        };
        if amount == 0 { return false; }
        let body = &mut self.messages[1].body;
        let tail = &SOURCE[body.len()..];
        let end = tail.char_indices().nth(amount).map_or(tail.len(), |(index, _)| index);
        body.push_str(&tail[..end]);
        self.delivered += tail[..end].chars().count();
        self.updates += 1;
        if body.len() == SOURCE.len() { self.running = false; }
        true
    }
}
