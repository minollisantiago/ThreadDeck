//! Local modal editing through modalkit's Vim grammar and buffer engine.
//! No editor action can submit, open files, execute shell commands or change windows.
use modalkit::{
    actions::{Action, CommandBarAction, Editable, EditorAction, EditAction, HistoryAction, InsertTextAction, PromptAction, Searchable},
    editing::{application::EmptyInfo, buffer::{CursorGroupId, EditBuffer}, context::EditContextBuilder, cursor::{Cursor, CursorGroup, CursorState}, store::Store},
    env::vim::{VimMode, command::CommandDescription, keybindings::{VimMachine, default_vim_keys}},
    key::TerminalKey,
    keybindings::BindingMachine,
    prelude::*,
};
use rune::{Caret, TextEdit};
use modalkit::editing::context::Resolve;
use std::{cell::RefCell, ops::Range};
#[path="vim_transform.rs"] mod transform;
#[path="vim_macros.rs"] mod macros;

#[derive(Default)]
struct SearchPaint {
    pattern: String,
    text: String,
    ranges: Vec<Range<usize>>,
    limited: bool,
}

pub struct Editor {
    macros: macros::Macros,
    pub wrap_width: f32,
    visual_head: Option<usize>,
    operator_pending: bool,
    keys: VimMachine<TerminalKey>,
    buffer: EditBuffer<EmptyInfo>,
    group: CursorGroupId,
    store: Store<EmptyInfo>,
    // The exact view last exported. Pointer/IME/native paste changes are external,
    // never permission to export a stale shadow document into a new draft.
    exported: (String, Vec<Caret>),
    pub command: Option<CommandLine>,
    pub status: Option<String>,
    search_history: Vec<String>,
    ex_history: Vec<String>,
    search_visible: bool,
    search_paint: RefCell<SearchPaint>,
}

/// Window-local ephemeral input, never serialized as a prompt or draft.
pub struct CommandLine {
    pub text: TextEdit,
    pub prompt: String,
    kind: CommandType,
    action: Action<EmptyInfo>,
    history: Option<HistoryBrowse>,
}

struct HistoryBrowse {
    scratch: (String, Vec<Caret>),
    index: usize,
    recalled: String,
}

fn cursor(text: &str, byte: usize) -> Cursor {
    let byte = text.floor_char_boundary(byte.min(text.len()));
    let before = &text[..byte];
    Cursor::new(before.bytes().filter(|b| *b == b'\n').count(), before.rsplit('\n').next().unwrap_or("").chars().count())
}
fn byte(text: &str, pos: &Cursor) -> usize {
    let start = text.match_indices('\n').nth(pos.y.saturating_sub(1)).map_or(text.len(), |(i, _)| i + 1);
    let start = if pos.y == 0 { 0 } else { start };
    start + text[start..].split('\n').next().unwrap_or("").char_indices().nth(pos.x).map_or_else(|| text[start..].split('\n').next().unwrap_or("").len(), |(i, _)| i)
}
fn next(text: &str, at: usize) -> usize { at + text[at..].chars().next().map_or(0, char::len_utf8) }

// Address syntax belongs to modalkit's Ex parser. Resolve its typed local line
// addresses here. Marks resolve only through this editor's mature cursor store;
// repeated search addresses use the same regex register and rope search as Vim.
fn ex_range(range: Option<&RangeSpec>, current: usize, last: usize, mark: impl Fn(Mark) -> Result<usize, String>, search: impl Fn(usize, MoveDir1D) -> Result<usize, String>) -> Result<(usize, usize), String> {
    fn address(ending: &RangeEnding, current: usize, last: usize, mark: &impl Fn(Mark) -> Result<usize, String>, search: &impl Fn(usize, MoveDir1D) -> Result<usize, String>) -> Result<usize, String> {
        let mut line = match ending.0 {
            RangeEndingType::Absolute(Count::Exact(count)) if count > 0 => count - 1,
            RangeEndingType::Current | RangeEndingType::Unspecified => current,
            RangeEndingType::Last => last,
            RangeEndingType::Mark(Specifier::Exact(value)) => mark(value)?,
            RangeEndingType::Search(direction) => search(current, direction)?,
            _ => return Err("Vim Ex: this line address is not available; no edit was applied.".into()),
        };
        for modifier in &ending.1 {
            line = match modifier {
                RangeEndingModifier::Offset(MoveDir1D::Next, Count::Exact(count)) => line.checked_add(*count),
                RangeEndingModifier::Offset(MoveDir1D::Previous, Count::Exact(count)) => line.checked_sub(*count),
                _ => None,
            }.ok_or_else(|| "Vim Ex: line offset is outside the draft.".to_string())?;
        }
        if line > last { return Err("Vim Ex: line address is outside the draft.".into()); }
        Ok(line)
    }
    let result = match range {
        None => (current, current),
        Some(RangeSpec::Single(RangeEnding(RangeEndingType::All, offsets))) if offsets.is_empty() => (0, last),
        Some(RangeSpec::Single(ending)) => { let line = address(ending, current, last, &mark, &search)?; (line, line) },
        Some(RangeSpec::Double(first, end, init)) => {
            let first = address(first, current, last, &mark, &search)?;
            let current = if *init == RangeSearchInit::Start { first } else { current };
            (first, address(end, current, last, &mark, &search)?)
        },
    };
    if result.0 > result.1 { return Err("Vim Ex: reversed line range; no edit was applied.".into()); }
    Ok(result)
}

// Local Ex arguments only. Do not use filename/string expansion or the host
// command dispatcher. Numeric tokens are counts, not numbered-register writes.
fn ex_arguments(input: &str, register_allowed: bool) -> Result<(Option<Register>, RegisterUpdateStyle, Option<usize>), String> {
    let mut words = input.split_whitespace();
    let mut register = None;
    let mut style = RegisterUpdateStyle::Replace;
    let mut token = words.next();
    if register_allowed && let Some(word) = token && !word.bytes().all(|byte| byte.is_ascii_digit()) {
        let value = word.strip_prefix('"').filter(|rest| !rest.is_empty()).unwrap_or(word);
        if value.chars().count() != 1 { return Err("Vim Ex: expected a local register and optional positive line count.".into()); }
        register = Some(match value.chars().next().unwrap() {
            ch @ 'a'..='z' => Register::Named(ch),
            ch @ 'A'..='Z' => { style = RegisterUpdateStyle::Append; Register::Named(ch.to_ascii_lowercase()) },
            '_' => Register::Blackhole,
            '"' => Register::Unnamed,
            _ => return Err("Vim Ex: only named, unnamed and blackhole local registers are available.".into()),
        });
        token = words.next();
    }
    let count = if let Some(word) = token {
        let count = if word.bytes().all(|byte| byte.is_ascii_digit()) { word.parse::<usize>().ok() } else { None };
        Some(count.filter(|count| (1..=10_000).contains(count)).ok_or_else(|| "Vim Ex: line count must be between 1 and 10000.".to_string())?)
    } else { None };
    if words.next().is_some() { return Err("Vim Ex: unexpected trailing arguments; no edit was applied.".into()); }
    Ok((register, style, count))
}

impl Editor {
    pub fn new(edit: &TextEdit) -> Self {
        // One sentinel newline belongs to the engine, never to the draft.
        let mut buffer = EditBuffer::from_str(String::new(), &format!("{}\n", edit.text));
        let group = buffer.create_group();
        buffer.set_leader(group, cursor(&edit.text, edit.focus));
        Self { macros: Default::default(), wrap_width: 600.0, visual_head: None, operator_pending: false, keys: default_vim_keys(), buffer, group, store: Store::default(),
            // The engine currently has only a location. Import a pre-existing
            // native selection even when this is the first key after expansion.
            exported: (edit.text.clone(), vec![Caret::caret(edit.focus)]), command: None, status: None,
            search_history: vec![], ex_history: vec![], search_visible: true,
            search_paint: RefCell::new(SearchPaint::default()) }
    }
    /// Preview a search without touching the engine's last search or caret.
    /// Cache by exact native text too, so paste/IME cannot leave stale byte ranges.
    pub fn search_matches(&self, text: &str) -> (Vec<Range<usize>>, bool) {
        let preview = self.command.as_ref().filter(|cmd| cmd.kind == CommandType::Search
            && !cmd.text.is_composing() && !cmd.text.text.is_empty());
        if !self.search_visible && preview.is_none() { return (vec![], false); }
        if preview.is_some_and(|cmd|cmd.text.text.len()>4096) { return (vec![],false); }
        let pattern = preview.map_or_else(||self.store.registers.get_last_search().to_string(),|cmd|cmd.text.text.clone());
        if pattern.is_empty() { return (vec![], false); }
        if text.len() > 1024 * 1024 { return (vec![], true); }
        let mut paint = self.search_paint.borrow_mut();
        if paint.pattern != pattern || paint.text != text {
            let mut ranges = vec![];
            let mut limited = false;
            if let Ok(regex) = regex::RegexBuilder::new(&pattern).size_limit(1024*1024).build() {
                let mut budget=64*1024*1024usize;
                for (index, hit) in regex.find_iter(text).take(4097).enumerate() {
                    if index == 4096 { limited = true; break; }
                    if !hit.is_empty() { ranges.push(hit.range()); }
                    if let Some(left)=budget.checked_sub(text.len()-hit.end()){budget=left;}
                    else {limited=true;break;}
                }
            }
            *paint = SearchPaint { pattern, text: text.into(), ranges, limited };
        }
        (paint.ranges.clone(), paint.limited)
    }
    /// Native command-line history only; recalling never executes an engine action.
    /// Up/Down filter by the unsubmitted text, restoring that text and selection
    /// after the newest match. Search directions share history; Ex stays separate.
    pub fn command_history(&mut self, previous: bool) {
        let Some(command) = self.command.as_mut() else { return; };
        if command.text.is_composing() { return; }
        let history = if command.kind == CommandType::Search { &self.search_history } else { &self.ex_history };
        if command.history.as_ref().is_some_and(|browse| browse.recalled != command.text.text) { command.history = None; }
        if command.history.is_none() {
            if !previous { return; }
            command.history = Some(HistoryBrowse { scratch: (command.text.text.clone(), command.text.carets()), index: history.len(), recalled: command.text.text.clone() });
        }
        let browse = command.history.as_mut().unwrap();
        let prefix = &browse.scratch.0;
        let index = if previous {
            (0..browse.index).rev().find(|index| history[*index].starts_with(prefix))
        } else {
            (browse.index + 1..history.len()).find(|index| history[*index].starts_with(prefix))
        };
        if let Some(index) = index {
            browse.index = index;
            browse.recalled = history[index].clone();
            // Preserve the native field's focus and identity/content revision.
            // Replacing TextEdit itself loses focus after the first recalled line.
            command.text.replace_text(&browse.recalled);
            command.text.set_caret(browse.recalled.len());
        } else if !previous {
            command.text.replace_text(&browse.scratch.0);
            command.text.set_carets(browse.scratch.1[0], browse.scratch.1[1..].to_vec());
            command.history = None;
        }
    }
    pub fn mode(&self) -> VimMode { self.keys.mode() }
    pub fn macro_indicator(&self) -> Option<String> { self.macros.indicator() }
    /// Pairing is a native edit. Capture the equivalent local keys only when
    /// the exact pre-edit model matched, never deriving keys from pasted text.
    pub fn recording_pair(&self, edit: &TextEdit) -> bool {
        self.macros.recording() && edit.anchor == edit.focus && self.exported.0 == edit.text
            && self.exported.1 == edit.carets()
    }
    pub fn capture_pair(&mut self, edit: &TextEdit) {
        use modalkit::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        let mut record = |code| self.macros.record(KeyEvent::new(code, KeyModifiers::NONE).into());
        match edit.text.len().cmp(&self.exported.0.len()) {
            std::cmp::Ordering::Greater => {
                record(KeyCode::Char(edit.text.as_bytes()[edit.focus-1] as char));
                record(KeyCode::Char(edit.text.as_bytes()[edit.focus] as char));
                record(KeyCode::Left);
            }
            std::cmp::Ordering::Equal => record(KeyCode::Right),
            std::cmp::Ordering::Less => { record(KeyCode::Backspace); record(KeyCode::Delete); }
        }
        let viewport = ViewportContext { corner: Cursor::default(), dimensions: (100, 30), wrap: false };
        if self.import(edit, &viewport).is_ok() {
            self.exported = (edit.text.clone(), edit.carets());
        } else { self.macros.reject(); }
    }
    /// Reflect native drags immediately, before the next key imports the range.
    /// Engine-owned line/block selections keep their actual moving cursor.
    pub fn native_visual(editor: Option<&Self>, edit: &TextEdit) -> (&'static str, usize) {
        let label = editor.map_or("NORMAL", Self::label);
        if edit.anchor == edit.focus && !editor.is_some_and(|e| e.visual_head.is_some()) {
            return (label, edit.focus);
        }
        let carets = edit.carets();
        if let Some(e) = editor {
            if e.mode() == VimMode::Insert || e.command.is_some() { return (label, edit.focus); }
            if e.exported.1 == carets && e.exported.0 == edit.text {
                return (label, e.visual_head.unwrap_or(edit.focus));
            }
        }
        if carets.len() == 1 && edit.anchor != edit.focus {
            let head = if edit.anchor < edit.focus { edit.text.floor_char_boundary(edit.focus - 1) } else { edit.focus };
            return ("VISUAL", head);
        }
        (if editor.is_some_and(|e| e.visual_head.is_some()) { "NORMAL" } else { label }, edit.focus)
    }
    pub fn label(&self) -> &'static str {
        if self.operator_pending {return "OPERATOR";}
        if let Some(mode) = self.keys.show_mode() {
            if mode.starts_with("-- REPLACE --") { return "REPLACE"; }
            if mode.starts_with("-- VISUAL BLOCK --") { return "VISUAL BLOCK"; }
            if mode.starts_with("-- VISUAL LINE --") { return "VISUAL LINE"; }
            if mode.starts_with("-- SELECT BLOCK --") { return "SELECT BLOCK"; }
            if mode.starts_with("-- SELECT LINE --") { return "SELECT LINE"; }
        }
        match self.mode() {
            VimMode::Insert => "INSERT", VimMode::Visual => "VISUAL", VimMode::Select => "SELECT",
            VimMode::OperationPending => "OPERATOR", VimMode::Command => "COMMAND", _ => "NORMAL",
        }
    }
    fn text(&self) -> String {
        let mut text = self.buffer.get_text();
        if text.ends_with('\n') { text.pop(); }
        text
    }
    fn ex(&mut self, input: &str, viewport: &ViewportContext<Cursor>) -> Result<(), String> {
        // Use the mature Ex parser, but never its default host-command machine:
        // that machine includes file/window/write operations. This is a closed
        // local edit allowlist, validated completely before touching the buffer.
        // modalkit 0.0.32 parses range numbers/offsets with usize::parse().unwrap().
        // Bound numeric runs BEFORE entering it, not by catching a panic after
        // state changes. Conservatively reject oversized literal runs too.
        if input.split(|ch: char| !ch.is_ascii_digit()).any(|number| !number.is_empty() && number.parse::<usize>().is_err()) {
            return Err("Vim Ex: line address or count is too large; no edit was applied.".into());
        }
        let mut command: CommandDescription = input.parse().map_err(|error| format!("Vim Ex: {error}"))?;
        // Modalkit treats #, @ and ~ as command-name characters. Recover
        // the original argument verbatim only for substitution delimiters.
        if let Some(at) = command.command.find(['#','@','~'])
            && matches!(&command.command[..at], "s" | "sub" | "substitute") {
            let prefix = command.command.split_off(at);
            command.arg.text = format!("{prefix}{}{}", if command.bang {"!"} else {""}, command.arg.untrimmed);
            command.bang = false;
        }
        let name = command.command.as_str();
        let global = matches!(name, "g" | "global" | "v" | "vglobal");
        let replace = global || matches!(name, "s" | "sub" | "substitute");
        let sort = matches!(name, "sor" | "sort");
        if matches!(name, "noh" | "nohl" | "nohlsearch") {
            if command.bang || command.range.is_some() || !command.arg.text.trim().is_empty() {
                return Err("Vim Ex: nohlsearch accepts no range, bang or arguments.".into());
            }
            self.search_visible = false;
            return Ok(());
        }
        let history = match name { "u" | "undo" => Some(HistoryAction::Undo(Count::Exact(1))), "red" | "redo" => Some(HistoryAction::Redo(Count::Exact(1))), _ => None };
        let operation = match name {
            "d" | "del" | "delete" => Some(EditAction::Delete(Specifier::Contextual, Specifier::Contextual)),
            "y" | "yank" => Some(EditAction::Yank(Specifier::Contextual, Specifier::Contextual)),
            "j" | "join" => Some(EditAction::Join(if command.bang { JoinStyle::NoChange } else { JoinStyle::OneSpace })),
            _ => None,
        };
        if history.is_none() && operation.is_none() && !sort && !replace && !name.is_empty() {
            return Err("This Ex command is not available in the prompt editor; it never sends or executes anything.".into());
        }
        if command.bang && !matches!(name, "j" | "join" | "sor" | "sort" | "g" | "global") || history.is_some() && (command.range.is_some() || !command.arg.text.trim().is_empty()) || name.is_empty() && !command.arg.text.trim().is_empty() {
            return Err("Vim Ex: unsupported arguments, range or bang; no local edit was applied.".into());
        }
        let (register, update, count) = if sort || replace { (None, RegisterUpdateStyle::Replace, None) } else { ex_arguments(&command.arg.text, matches!(name, "d" | "del" | "delete" | "y" | "yank"))? };
        let context = EditContextBuilder::default().target_shape(Some(TargetShape::LineWise)).register(register).register_update(update).build();
        if let Some(history) = history {
            return self.buffer.editor_command(&EditorAction::History(history), &(self.group, viewport, &context), &mut self.store).map(|_| ()).map_err(|error| format!("Vim: {error}"));
        }
        if name.is_empty() && command.range.is_none() { return Ok(()); }
        let text = self.text();
        let last = text.bytes().filter(|byte| *byte == b'\n').count();
        let current = self.buffer.get_leader(self.group).y.min(last);
        // Unlike delete/yank, an unaddressed sort covers the entire draft.
        let all = RangeSpec::Single(RangeEnding(RangeEndingType::All, vec![]));
        let range = if (sort || global) && command.range.is_none() { Some(&all) } else { command.range.as_ref() };
        let (mut first, mut end) = ex_range(range, current, last, |mark| {
            self.store.cursors.get_mark(String::new(), mark).map(|cursor| cursor.y).map_err(|error| format!("Vim Ex: {error}"))
        }, |line, direction| {
            let pattern = self.store.registers.get_last_search().to_string();
            if pattern.is_empty() { return Err("Vim Ex: no previous search pattern; no edit was applied.".into()); }
            let regex = regex::Regex::new(&pattern).map_err(|error| format!("Vim Ex: {error}"))?;
            // Ex addresses start after/before the current LINE, not the draft
            // caret column. Search the mature rope without moving any cursors,
            // touching registers or publishing marks until ALL addresses validate.
            let column = if direction == MoveDir1D::Next { text.split('\n').nth(line).unwrap_or("").chars().count() } else { 0 };
            self.buffer.get().find_regex(&Cursor::new(line, column), direction, &regex, 1)
                .map(|range| range.start.y)
                .filter(|line| *line <= last)
                .ok_or_else(|| "Vim Ex: search pattern not found; no edit was applied.".into())
        })?;
        if replace {
            let invert = global.then_some(command.bang || name.starts_with('v'));
            let previous = self.store.registers.get_last_search().to_string();
            let edit = transform::transform(&text, first..=end, &command.arg.text, invert, &previous)?;
            let mut replacement = TextEdit::new(edit.text);
            replacement.set_caret(edit.caret);
            self.import(&replacement, viewport)?;
            self.store.registers.set_last_search(edit.search.as_str());
            self.search_visible = true;
            return Ok(());
        }
        if sort {
            if text.len() > 1024 * 1024 || end - first + 1 > 10_000 {
                return Err("Vim Ex: sort exceeds the 1 MiB / 10000-line local editing limit; no edit was applied.".into());
            }
            // Sort only validated local lines. Stable keys retain the first spelling
            // for :sort iu. Patterns only select a local comparison key.
            let mut lines: Vec<_> = text.split('\n').collect();
            let sorted = transform::sort(&lines[first..=end], &command.arg.text, command.bang)?;
            lines.splice(first..=end, sorted);
            let mut replacement = TextEdit::new(&lines.join("\n"));
            replacement.set_caret(byte(&replacement.text, &Cursor::new(first, 0)));
            // Import the validated transformation through the same mature buffer
            // and blackhole replacement used for native edits: one undo, no yank
            // register overwrite, no replacement of the editor/history/marks store.
            self.import(&replacement, viewport)?;
            return Ok(());
        }
        if let Some(count) = count {
            // Vim's trailing count starts at the final addressed line, not the
            // beginning of an explicit range. Validate the entire span first.
            first = end;
            end = first.checked_add(count - 1).filter(|end| *end <= last).ok_or_else(|| "Vim Ex: counted range is outside the draft.".to_string())?;
        } else if matches!(name, "j" | "join") && command.range.is_none() { end = (first + 1).min(last); }
        if let Some(operation) = operation {
            let selection = CursorState::Selection(Cursor::new(end, 0), Cursor::new(first, 0), TargetShape::LineWise);
            self.buffer.set_group(self.group, CursorGroup::new(selection, vec![]));
            self.buffer.editor_command(&EditorAction::Edit(Specifier::Exact(operation), EditTarget::Selection), &(self.group, viewport, &context), &mut self.store).map_err(|error| format!("Vim: {error}"))?;
            self.buffer.editor_command(&EditorAction::History(HistoryAction::Checkpoint), &(self.group, viewport, &context), &mut self.store).map_err(|error| format!("Vim: {error}"))?;
        } else {
            self.buffer.set_leader(self.group, Cursor::new(end, 0));
        }
        Ok(())
    }
    fn import_native_selection(&mut self, edit: &TextEdit) {
        use modalkit::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        // A pointer gesture supersedes a pending operator or previous Visual
        // shape. Keep the machine (and dot history), buffer and registers. The
        // transition's automatic cursor motions are replaced by the exact range.
        self.keys.reset_mode();
        if edit.anchor != edit.focus {
            self.keys.input_key(KeyEvent::new(KeyCode::Char('v'), KeyModifiers::NONE).into());
        }
        while self.keys.pop().is_some() {}
        let leader = if edit.anchor == edit.focus {
            CursorState::Location(cursor(&edit.text, edit.focus))
        } else {
            // Rune's upper byte boundary is exclusive, Vim's is inclusive.
            // Shrink only the high end, including when it is the fixed anchor.
            let low = cursor(&edit.text, edit.anchor.min(edit.focus));
            let high = cursor(&edit.text, edit.text.floor_char_boundary(edit.anchor.max(edit.focus) - 1));
            let (head, anchor) = if edit.anchor < edit.focus { (high, low) } else { (low, high) };
            CursorState::Selection(head, anchor, TargetShape::CharWise)
        };
        self.buffer.set_group(self.group, CursorGroup::new(leader, vec![]));
    }
    fn import(&mut self, edit: &TextEdit, viewport: &ViewportContext<Cursor>) -> Result<(), String> {
        let old = self.text();
        if old != edit.text {
            // Import only the changed range as an ordinary engine edit, retaining
            // undo checkpoints and registers across native IME/paste operations.
            let common = old.chars().zip(edit.text.chars()).take_while(|(a, b)| a == b).map(|(c, _)| c.len_utf8()).sum::<usize>();
            let tail = old[common..].chars().rev().zip(edit.text[common..].chars().rev()).take_while(|(a, b)| a == b).map(|(c, _)| c.len_utf8()).sum::<usize>();
            let (end, new_end) = (old.len() - tail, edit.text.len() - tail);
            let context = EditContextBuilder::default().insert_style(Some(InsertStyle::Insert)).build();
            let ctx = (self.group, viewport, &context);
            if end > common {
                let last = old[..end].char_indices().next_back().unwrap().0;
                let selection = CursorState::Selection(cursor(&old, last), cursor(&old, common), TargetShape::CharWise);
                self.buffer.set_group(self.group, CursorGroup::new(selection, vec![]));
                self.buffer.editor_command(&EditorAction::Edit(Specifier::Exact(EditAction::Delete(Specifier::Exact(Register::Blackhole), Specifier::Contextual)), EditTarget::Selection), &ctx, &mut self.store).map_err(|e| e.to_string())?;
            }
            self.buffer.set_leader(self.group, cursor(&old[..common], common));
            if new_end > common {
                self.buffer.editor_command(&EditorAction::InsertText(InsertTextAction::Transcribe(edit.text[common..new_end].into(), MoveDir1D::Previous, Count::Exact(1))), &ctx, &mut self.store).map_err(|e| e.to_string())?;
            }
            if self.text() != edit.text { return Err("Native edit could not be synchronized; draft was preserved. Toggle Vim off to continue.".into()); }
            if self.mode() != VimMode::Insert {
                self.buffer.editor_command(&EditorAction::History(HistoryAction::Checkpoint), &ctx, &mut self.store).map_err(|e| e.to_string())?;
            }
        }
        let carets = edit.carets();
        if self.mode() == VimMode::Insert {
            // Native paste can update all block-Insert carets; native clicking can
            // also collapse or replace that group without changing any text.
            // set_leader alone either loses imported followers after a text diff
            // or leaves stale followers behind after a pointer collapse.
            // Native selected Insert edits/navigation stay in TextEdit. A modal
            // transition (notably Escape) imports their moving endpoints only;
            // it must neither delete selected text nor retain old block followers.
            let location = |caret: &Caret| CursorState::Location(cursor(&edit.text, caret.focus));
            self.buffer.set_group(self.group, CursorGroup::new(location(&carets[0]), carets[1..].iter().map(location).collect()));
        } else if self.command.is_none() && carets.len() == 1 && (edit.anchor != edit.focus
            || matches!(self.mode(), VimMode::Visual | VimMode::Select)) {
            self.import_native_selection(edit);
        } else {
            self.buffer.set_leader(self.group, cursor(&edit.text, edit.focus));
        }
        Ok(())
    }
    pub fn key(&mut self, key: TerminalKey, edit: &mut TextEdit) {
        // A draft changed outside the modal engine (native paste, IME, undo or
        // pointer selection). Never overwrite it with an older modal buffer.
        self.status = None;
        if edit.text != self.exported.0 && !edit.has_history() {
            *self = Self { wrap_width: self.wrap_width, ..Self::new(edit) };
        }
        let viewport = ViewportContext { corner: Cursor::default(), dimensions: (100, 30), wrap: false };
        if edit.text != self.exported.0 || edit.carets() != self.exported.1 {
            // A mouse, clipboard or IME edit has no equivalent recorded key.
            self.macros.reject();
            if let Err(error) = self.import(edit, &viewport) { self.status = Some(error); return; }
        }
        self.macros.record(key);
        self.keys.input_key(key);
        let mut queued = Vec::new().into_iter();
        let mut playing = false;
        let mut dot = false;
        let mut insert_exit = false;
        // Bound repeat/macro expansion. Editor-only actions have no app authority.
        let mut remaining = 4096;
        while remaining > 0 {
            let Some((action, context)) = self.keys.pop() else {
                if self.status.is_some() { break; }
                let Some(next) = queued.next() else { break; };
                playing = true;
                dot = false;
                self.keys.input_key(next);
                continue;
            };
            remaining -= 1;
            if playing && matches!(action, Action::Macro(_) | Action::CommandBar(_) | Action::Prompt(_)) {
                self.status = Some("Macro stopped: nested playback and command lines are unavailable.".into());
                break;
            }
            if let Action::Macro(action) = action {
                match self.macros.action(action, &context) {
                    Ok(keys) => queued = keys.into_iter(),
                    Err(error) => self.status = Some(error.into()),
                }
                continue;
            }
            // The repeat sequence retains Insert actions and follower cleanup,
            // but modalkit omits Escape's final one-column motion. Restore it
            // before the checkpoint, using the same line-local engine motion.
            if dot && context.get_insert_style().is_some() { insert_exit = true; }
            if matches!(action, Action::Editor(EditorAction::History(HistoryAction::Checkpoint))) {
                if insert_exit {
                    let left = EditorAction::Edit(Specifier::Exact(EditAction::Motion),
                        EditTarget::Motion(MoveType::Column(MoveDir1D::Previous, false), Count::Exact(1)));
                    if let Err(error) = self.buffer.editor_command(&left, &(self.group, &viewport, &context), &mut self.store) {
                        self.status = Some(format!("Vim: {error}"));
                    }
                    insert_exit = false;
                }
                if playing { continue; } // One undo checkpoint for the whole invocation.
            }
            let register = context.get_register().unwrap_or_else(|| self.store.registers.get_default_register());
            let register_size = self.store.registers.get(&register).map_or(0, |cell| cell.value.len());
            let estimate = self.buffer.get().len().saturating_add(register_size).saturating_mul(4).max(1);
            let count = context.get_count().unwrap_or(1);
            if count > 10_000 || count.saturating_mul(estimate) > 8 * 1024 * 1024 {
                self.status = Some("Vim count or text exceeds the prompt editor's bounded local editing limit. Turn Vim off for ordinary editing.".into()); continue;
            }
            match action {
                Action::CommandBar(CommandBarAction::Focus(prompt, kind, action)) => {
                    self.macros.reject();
                    // The engine owns the selection endpoints and adjusted marks.
                    // Ex from Visual mode initially addresses those full lines,
                    // including a rectangular selection, as in Vim/CodeMirror.
                    let initial = if kind == CommandType::Command && self.buffer.get_leader_selection(self.group).is_some() { "'<,'>" } else { "" };
                    self.command = Some(CommandLine { text: TextEdit::new(initial), prompt, kind, action: *action, history: None });
                }
                Action::Prompt(prompt) if self.command.is_some() => {
                    let command = self.command.take().unwrap();
                    if prompt == PromptAction::Submit {
                        // Window/draft-local, bounded, and never persisted. Even a
                        // refused Ex line is inert on recall and must pass the same
                        // closed allowlist again on explicit Enter.
                        if !command.text.text.is_empty() && command.text.text.len() <= 4096 {
                            let history = if command.kind == CommandType::Search { &mut self.search_history } else { &mut self.ex_history };
                            if history.last() != Some(&command.text.text) {
                                if history.len() == 100 { history.remove(0); }
                                history.push(command.text.text.clone());
                            }
                        }
                        if command.text.text.len() > 4096 {
                            self.status = Some("Vim command/search line exceeds the 4 KiB local limit.".into());
                        } else if command.kind == CommandType::Search {
                            self.search_visible = true;
                            if !command.text.text.is_empty() { self.store.registers.set_last_search(command.text.text.as_str()); }
                            if let Action::Editor(action) = command.action {
                                // CommandExit restores the engine's saved operator,
                                // count, direction and Visual shape in this context.
                                // Focus's context deliberately has no Visual shape.
                                if let Err(error) = self.buffer.editor_command(&action, &(self.group, &viewport, &context), &mut self.store) {
                                    self.status = Some(format!("Vim: {error}"));
                                }
                            }
                        } else {
                            if let Err(error) = self.ex(&command.text.text, &viewport) { self.status = Some(error); }
                        }
                    }
                }
                // The real native command TextEdit owns typing, IME, selection and
                // clipboard. Never apply Command-mode editor actions to the draft.
                Action::Editor(_) if self.command.is_some() => {},
                Action::Search(dir, count) => {
                    self.search_visible = true;
                    if let Err(error) = self.buffer.search(dir, count, &(self.group, &viewport, &context), &mut self.store) {
                        self.status = Some(format!("Vim: {error}"));
                    }
                }
                Action::Editor(EditorAction::Complete(_, CompletionType::File, _)) => {
                    self.status = Some("File-system completion is not available in the prompt editor.".into());
                }
                Action::Editor(EditorAction::Edit(operation, EditTarget::Motion(movement @ (MoveType::ScreenLine(_) | MoveType::ScreenLinePos(_) | MoveType::ScreenFirstWord(_)), repeat))) => {
                    let source = self.text();
                    let at = byte(&source, &self.buffer.get_leader(self.group));
                    let Some(target) = crate::editor_presentation::screen_target(&source, self.wrap_width, at, &movement, context.resolve(&repeat)) else {
                        self.status = Some("Vim: could not measure this screen row.".into());
                        continue;
                    };
                    if matches!(context.resolve(&operation), EditAction::Motion) {
                        // Updating just the head preserves an existing Visual anchor and shape.
                        self.buffer.set_leader(self.group, cursor(&source, target));
                    } else if target != at {
                        // CodeMirror's screen operators use an exclusive destination.
                        let lo = cursor(&source, at.min(target));
                        let hi = cursor(&source, source.floor_char_boundary(at.max(target) - 1));
                        let selection = CursorState::Selection(lo, hi, TargetShape::CharWise);
                        self.buffer.set_group(self.group, CursorGroup::new(selection, vec![]));
                        let action = EditorAction::Edit(operation, EditTarget::Selection);
                        if let Err(error) = self.buffer.editor_command(&action, &(self.group, &viewport, &context), &mut self.store) {
                            self.status = Some(format!("Vim: {error}"));
                        }
                    }
                }
                Action::Editor(action) => {
                    if matches!(&action, EditorAction::Edit(_, EditTarget::Search(..))) { self.search_visible = true; }
                    if let Err(error) = self.buffer.editor_command(&action, &(self.group, &viewport, &context), &mut self.store) {
                        self.status = Some(format!("Vim: {error}"));
                    }
                }
                Action::Repeat(sequence) => {
                    dot = sequence == RepeatType::EditSequence;
                    self.keys.repeat(sequence, Some(context));
                }
                Action::NoOp => {},
                _ => self.status = Some("This Vim command is not available in the prompt editor; it never sends or executes anything.".into()),
            }
        }
        if self.status.is_some() { self.macros.reject(); }
        if remaining == 0 || playing && (self.status.is_some() || self.mode() != VimMode::Normal) {
            self.keys = default_vim_keys();
            self.macros.cancel();
            self.status.get_or_insert_with(|| "Vim replay stopped; returned to Normal.".into());
        }
        if playing {
            let checkpoint = EditorAction::History(HistoryAction::Checkpoint);
            if let Err(error) = self.buffer.editor_command(&checkpoint, &(self.group, &viewport, &Default::default()), &mut self.store) {
                self.status = Some(format!("Vim: {error}"));
            }
        }
        // Operator-pending is a fallthrough in modalkit, so mode() stays
        // Normal. Read a snapshot: keys.context() would consume the operator.
        self.operator_pending = self.mode()==VimMode::Normal && {
            let context=modalkit::editing::context::EditContext::from(self.keys.state().clone());
            !matches!(context.resolve(&Specifier::<EditAction>::Contextual),EditAction::Motion)
        };
        let text = self.text();
        if edit.text != text { edit.replace_text_recorded(text); }
        let head = self.buffer.get_leader(self.group);
        let focus = byte(&edit.text, &head);
        self.visual_head=None;
        if let Some((start, end, shape)) = self.buffer.get_leader_selection(self.group) {
            self.visual_head=Some(focus);
            // modalkit exposes the current selection but leaves the conventional
            // Visual marks to its host. Store them in its adjusted cursor store,
            // never as untracked native byte offsets or cross-draft state.
            self.store.cursors.set_mark(String::new(), Mark::VisualBegin, start.clone());
            self.store.cursors.set_mark(String::new(), Mark::VisualEnd, end.clone());
            // get_leader_selection returns sorted endpoints, not head/anchor.
            // Preserve the engine's actual moving endpoint in the native field.
            let anchor = if head == start { end } else { start };
            if shape == TargetShape::BlockWise {
                // Paint the actual engine rectangle, not a flattened selection
                // through intervening line ends. Short lines clamp to EOL without
                // selecting their newline; UTF-8 column mapping stays line-local.
                let left = head.x.min(anchor.x); let right = head.x.max(anchor.x).saturating_add(1);
                let selection = |line| {
                    let start = byte(&edit.text, &Cursor::new(line, left));
                    let end = byte(&edit.text, &Cursor::new(line, right));
                    if head.x >= anchor.x { Caret::selection(start, end) } else { Caret::selection(end, start) }
                };
                let primary = selection(head.y);
                let secondary: Vec<_> = (head.y.min(anchor.y)..=head.y.max(anchor.y)).filter(|line| *line != head.y).map(selection).collect();
                edit.set_carets(primary, secondary);
            } else {
                let (mut a, mut b) = (byte(&edit.text, &anchor), byte(&edit.text, &head));
                match shape {
                    TargetShape::LineWise => {
                        let low = a.min(b); let high = a.max(b);
                        let start = edit.text[..low].rfind('\n').map_or(0, |i| i + 1);
                        let end = edit.text[high..].find('\n').map_or(edit.text.len(), |i| high + i + 1);
                        if a <= b { a = start; b = end; } else { a = end; b = start; }
                    }
                    _ => if a <= b { b = next(&edit.text, b); } else { a = next(&edit.text, a); },
                }
                edit.set_selection(a, b);
            }
        } else {
            let secondary = self.buffer.get_followers(self.group).iter().map(|cursor| Caret::caret(byte(&edit.text, cursor))).collect::<Vec<_>>();
            edit.set_carets(Caret::caret(focus), secondary);
        }
        self.exported = (edit.text.clone(), edit.carets());
    }
}

#[cfg(test)] mod tests {
    use super::*;
    use modalkit::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    fn run(editor: &mut Editor, edit: &mut TextEdit, keys: &str) {
        for ch in keys.chars() {
            if ch != '\u{1b}' && ch != '\n' && let Some(command) = &mut editor.command { command.text.insert(&ch.to_string()); continue; }
            let code = if ch == '\u{1b}' { KeyCode::Esc } else if ch == '\n' { KeyCode::Enter } else { KeyCode::Char(ch) };
            editor.key(KeyEvent::new(code, KeyModifiers::NONE).into(), edit);
        }
    }
    #[test] fn native_selection_deletes_only_the_selected_bytes_and_undo_restores_them() {
        for (text, start, end) in [("one two three", 4, 7), ("aé🦉尾z", 1, 10), ("a\nb\nc", 1, 4), ("last", 0, 4)] {
            for (anchor, focus) in [(start, end), (end, start)] {
                for op in ["x", "d"] {
                    let mut edit = TextEdit::new(text);
                    let mut editor = Editor::new(&edit);
                    edit.set_selection(anchor, focus);
                    run(&mut editor, &mut edit, op);
                    assert_eq!(edit.text, format!("{}{}", &text[..start], &text[end..]), "{op} {anchor}→{focus}");
                    assert_eq!(editor.label(), "NORMAL");
                    run(&mut editor, &mut edit, "u");
                    assert_eq!(edit.text, text);
                }
            }
        }
    }
    #[test] fn native_selection_preserves_direction_escape_and_registers() {
        for (anchor, focus, head) in [(4,7,6), (7,4,4)] {
            let mut edit = TextEdit::new("one two three");
            edit.set_selection(anchor, focus);
            let mut editor = Editor::new(&edit);
            run(&mut editor, &mut edit, "\u{1b}");
            assert_eq!((edit.anchor, edit.focus), (head, head));
            assert_eq!(edit.text, "one two three");
            edit.set_selection(anchor, focus);
            run(&mut editor, &mut edit, "yp");
            assert_eq!(edit.text, "one ttwowo three");
            run(&mut editor, &mut edit, "u");
            edit.set_selection(anchor, focus);
            run(&mut editor, &mut edit, "\"ay");
            assert_eq!(editor.store.registers.get(&Register::Named('a')).unwrap().value.to_string(), "two");
        }
    }
    #[test] fn native_selection_supersedes_pending_operations_and_stale_visual_ranges() {
        for prefix in ["d", "f", "g", "V", "vl", "3"] {
            let mut edit = TextEdit::new("one two three"); edit.set_caret(0);
            let mut editor = Editor::new(&edit);
            run(&mut editor, &mut edit, prefix);
            edit.set_selection(7,4);
            run(&mut editor, &mut edit, "cX\u{1b}");
            assert_eq!(edit.text, "one X three", "{prefix}");
            run(&mut editor, &mut edit, "u0V");
            edit.set_caret(4);
            run(&mut editor, &mut edit, "x");
            assert_eq!(edit.text, "one wo three");
        }
    }
    #[test] fn replay_dot_leaves_the_caret_on_the_final_inserted_character() {
        for value in ["X", "hello", "é尾"] {
            let mut edit = TextEdit::new("one two\nthree four"); edit.set_caret(0);
            let mut editor = Editor::new(&edit);
            run(&mut editor, &mut edit, &format!("ciw{value}\u{1b}j0."));
            let expected = format!("{value} two\n{value} four");
            assert_eq!(edit.text, expected);
            assert_eq!(edit.focus, expected[..expected.rfind(' ').unwrap()].char_indices().next_back().unwrap().0);
            run(&mut editor, &mut edit, "x");
            assert_eq!(edit.text, format!("{value} two\n{} four", &value[..value.char_indices().next_back().unwrap().0]));
        }
    }
    #[test] fn replay_macro_records_plays_repeats_counts_and_undoes() {
        let mut edit = TextEdit::new("ab\ncdefgh"); edit.set_caret(0);
        let mut editor = Editor::new(&edit);
        run(&mut editor, &mut edit, "qaxqj@a");
        assert_eq!(edit.text,"b\ndefgh");
        run(&mut editor, &mut edit,"2@@");
        assert_eq!(edit.text,"b\nfgh");
        run(&mut editor, &mut edit,"u");
        assert_eq!(edit.text,"b\ndefgh");
    }
    #[test] fn replay_macro_append_unicode_and_limits_are_local() {
        let mut edit = TextEdit::new("a\nb"); edit.set_caret(0);
        let mut editor = Editor::new(&edit);
        run(&mut editor, &mut edit, "qaA尾\u{1b}qqAA!\u{1b}qj@a");
        assert_eq!(edit.text, "a尾!\nb尾!");
        run(&mut editor, &mut edit, "101@a");
        assert!(editor.status.as_ref().unwrap().contains("100 repetitions"));
        run(&mut editor, &mut edit, &format!("qb{}q", "h".repeat(257)));
        assert!(editor.status.as_ref().unwrap().contains("discarded"));
        run(&mut editor, &mut edit, "@b");
        assert_eq!(edit.text, "a尾!\nb尾!");
        assert!(editor.status.is_some());
        edit.clear();
        run(&mut editor, &mut edit, "@a");
        assert_eq!(edit.text, "");
        assert!(editor.status.is_some());
    }
    #[test] fn replay_macro_rejects_commands_nested_calls_and_external_text() {
        for keys in ["qa:!never\nq", "qa@aq", "qa/foo\nq"] {
            let mut edit = TextEdit::new("foo bar"); edit.set_caret(0);
            let mut editor = Editor::new(&edit);
            run(&mut editor, &mut edit, keys);
            assert!(editor.macro_indicator().is_none());
            run(&mut editor, &mut edit, "@a");
            assert!(editor.status.as_ref().unwrap().contains("No recording"));
            assert!(editor.command.is_none());
            assert_eq!(edit.text,"foo bar");
            run(&mut editor, &mut edit,"qbi");
            edit.insert(":send\n");
            run(&mut editor, &mut edit,"\u{1b}q@b");
            assert!(editor.status.as_ref().unwrap().contains("No recording"));
            assert_eq!(edit.text.matches(":send").count(),1);
        }
    }
    #[test] fn grammar_operators_counts_text_objects_registers_and_dot_are_engine_owned() {
        let mut edit = TextEdit::new("one two three\nfour five\n"); edit.set_caret(0);
        let mut editor = Editor::new(&edit);
        run(&mut editor, &mut edit, "dw"); assert_eq!(edit.text, "two three\nfour five\n");
        run(&mut editor, &mut edit, "u"); assert_eq!(edit.text, "one two three\nfour five\n");
        run(&mut editor, &mut edit, "gg02dw"); assert_eq!(edit.text, "three\nfour five\n");
        run(&mut editor, &mut edit, "ciwhello\u{1b}"); assert_eq!(edit.text, "hello\nfour five\n");
        run(&mut editor, &mut edit, "j0."); assert_eq!(edit.text, "hello\nhello five\n");
    }
    #[test] fn no_sentinel_leaks_and_unicode_selections_use_valid_bytes() {
        let mut edit = TextEdit::new("café 🦀\n尾"); edit.set_caret(0);
        let mut editor = Editor::new(&edit);
        run(&mut editor, &mut edit, "A!\u{1b}"); assert_eq!(edit.text, "café 🦀!\n尾");
        run(&mut editor, &mut edit, "gg0ve"); assert_eq!(edit.selected(), "café");
        run(&mut editor, &mut edit, "d"); assert_eq!(edit.text, " 🦀!\n尾");
        assert!(edit.text.is_char_boundary(edit.anchor) && edit.text.is_char_boundary(edit.focus));
    }
    #[test] fn external_edits_are_never_overwritten_by_stale_modal_text() {
        let mut edit = TextEdit::new("original"); edit.set_caret(0);
        let mut editor = Editor::new(&edit);
        run(&mut editor, &mut edit, "i");
        edit.insert("日本語");
        run(&mut editor, &mut edit, "!\u{1b}"); assert_eq!(edit.text, "日本語!original");
        run(&mut editor, &mut edit, "u"); assert_eq!(edit.text, "original");
    }
    #[test] fn native_replacement_deletion_and_submitted_clear_do_not_revive_prior_work() {
        let mut edit = TextEdit::new("first café second"); edit.set_caret(0);
        let mut editor = Editor::new(&edit);
        run(&mut editor, &mut edit, "i");
        edit.set_selection(6, 11); edit.insert("尾");
        run(&mut editor, &mut edit, "\u{1b}"); assert_eq!(edit.text, "first 尾 second");
        run(&mut editor, &mut edit, "u"); assert_eq!(edit.text, "first café second");
        edit.clear(); run(&mut editor, &mut edit, "u"); assert_eq!(edit.text, "");
        assert_eq!((edit.anchor, edit.focus), (0, 0));
    }
    #[test] fn linewise_yank_paste_and_escape_preserve_exact_trailing_newlines() {
        let mut edit = TextEdit::new("one\ntwo"); edit.set_caret(0);
        let mut editor = Editor::new(&edit);
        run(&mut editor, &mut edit, "yyp"); assert_eq!(edit.text, "one\none\ntwo");
        run(&mut editor, &mut edit, "V"); assert_eq!(edit.selected(), "one\n");
        run(&mut editor, &mut edit, "\u{1b}\u{1b}"); assert_eq!(edit.selected(), ""); assert_eq!(editor.label(), "NORMAL");
        run(&mut editor, &mut edit, "ggdG"); assert_eq!(edit.text, "");
    }
    #[test] fn unsafe_ex_lines_never_execute_or_insert_command_text_into_the_draft() {
        for command in [":!echo dangerous", ":wq", ":edit /tmp/private", ":send", ":source private"] {
            let mut edit = TextEdit::new("preserved prompt"); edit.set_caret(0);
            let mut editor = Editor::new(&edit);
            run(&mut editor, &mut edit, command);
            assert_eq!(edit.text, "preserved prompt");
            assert_eq!(editor.command.as_ref().unwrap().text.text, &command[1..]);
            run(&mut editor, &mut edit, "\n");
            assert!(editor.status.as_ref().is_some_and(|status| status.contains("not available")));
            run(&mut editor, &mut edit, "\u{1b}A!\u{1b}"); assert_eq!(edit.text, "preserved prompt!");
        }
    }
    #[test] fn separate_search_line_uses_engine_regex_direction_repeat_and_unicode() {
        let mut edit = TextEdit::new("one café two café three café"); edit.set_caret(0);
        let mut editor = Editor::new(&edit);
        run(&mut editor, &mut edit, "/caf.\n"); assert_eq!(edit.focus, 4); assert_eq!(edit.text, "one café two café three café");
        run(&mut editor, &mut edit, "n"); assert_eq!(edit.focus, 14);
        run(&mut editor, &mut edit, "N"); assert_eq!(edit.focus, 4);
        run(&mut editor, &mut edit, "?caf.\n"); assert_eq!(edit.focus, 26);
        run(&mut editor, &mut edit, "n"); assert_eq!(edit.focus, 14);
        run(&mut editor, &mut edit, "/[\n"); assert!(editor.status.is_some()); assert_eq!(edit.focus, 14);
    }
    #[test] fn search_cancel_and_operator_search_preserve_engine_history() {
        let mut edit = TextEdit::new("one two three two"); edit.set_caret(0);
        let mut editor = Editor::new(&edit);
        run(&mut editor, &mut edit, "/three\u{1b}"); assert_eq!(edit.focus, 0); assert_eq!(editor.mode(), VimMode::Normal);
        run(&mut editor, &mut edit, "d/two\n"); assert_eq!(edit.text, "two three two");
        run(&mut editor, &mut edit, "u"); assert_eq!(edit.text, "one two three two");
        run(&mut editor, &mut edit, "gg0/two\n"); assert_eq!(edit.focus, 4);
        run(&mut editor, &mut edit, "/\n"); assert_eq!(edit.focus, 14);
    }
    #[test] fn search_preserves_count_change_and_visual_mode_and_bounds() {
        let mut edit = TextEdit::new("one two three two"); edit.set_caret(0);
        let mut editor = Editor::new(&edit);
        run(&mut editor, &mut edit, "2/two\n"); assert_eq!(edit.focus, 14);
        run(&mut editor, &mut edit, "gg0c/two\nhello \u{1b}"); assert_eq!(edit.text, "hello two three two");
        run(&mut editor, &mut edit, "u"); assert_eq!(edit.text, "one two three two");
        run(&mut editor, &mut edit, "gg0v/three\n"); assert_eq!(editor.mode(), VimMode::Visual); assert_eq!(edit.selected(), "one two t");
        run(&mut editor, &mut edit, "/two\u{1b}"); assert_eq!(editor.mode(), VimMode::Visual); assert_eq!(edit.selected(), "one two t");
        run(&mut editor, &mut edit, "\u{1b}/"); editor.command.as_mut().unwrap().text.insert(&"a".repeat(4097));
        let before = edit.text.clone(); let focus = edit.focus;
        run(&mut editor, &mut edit, "\n"); assert_eq!(edit.text, before); assert_eq!(edit.focus, focus);
        assert!(editor.status.as_ref().unwrap().contains("4 KiB")); assert!(editor.command.is_none());
    }
    #[test] fn local_ex_uses_mature_parser_and_engine_for_line_edits_and_history() {
        let mut edit = TextEdit::new("one\ncafé\nthree\nfour"); edit.set_caret(0);
        let mut editor = Editor::new(&edit);
        run(&mut editor, &mut edit, ":2,3delete\n"); assert_eq!(edit.text, "one\nfour"); assert!(editor.status.is_none());
        run(&mut editor, &mut edit, ":undo\n"); assert_eq!(edit.text, "one\ncafé\nthree\nfour");
        run(&mut editor, &mut edit, ":redo\n"); assert_eq!(edit.text, "one\nfour");
        run(&mut editor, &mut edit, ":u\n:1yank\nGp"); assert_eq!(edit.text, "one\ncafé\nthree\nfour\none");
        run(&mut editor, &mut edit, ":1,2join\n"); assert_eq!(edit.text, "one café\nthree\nfour\none");
        run(&mut editor, &mut edit, ":u\n:1,2j!\n"); assert_eq!(edit.text, "onecafé\nthree\nfour\none");
    }
    #[test] fn local_ex_sort_is_bounded_atomic_and_shares_modal_undo() {
        let original = "keep\nzèbre\nAlpha\nalpha\nAlpha\n尾\nend";
        let mut edit = TextEdit::new(original); edit.set_caret(0);
        let mut editor = Editor::new(&edit);
        run(&mut editor, &mut edit, "\"ayy:2,6sort iu\n");
        assert!(editor.status.is_none(), "{:?}", editor.status);
        assert_eq!(edit.text, "keep\nAlpha\nzèbre\n尾\nend");
        assert_eq!(edit.focus, 5);
        assert_eq!(editor.store.registers.get(&Register::Named('a')).unwrap().value.to_string(), "keep\n");
        run(&mut editor, &mut edit, "u"); assert_eq!(edit.text, original);
        run(&mut editor, &mut edit, ":redo\n"); assert_eq!(edit.text, "keep\nAlpha\nzèbre\n尾\nend");
        run(&mut editor, &mut edit, "u:2,6sort!\n");
        assert_eq!(edit.text, "keep\n尾\nzèbre\nalpha\nAlpha\nAlpha\nend");
        run(&mut editor, &mut edit, "u"); assert_eq!(edit.text, original);
        for line in [":sort nx\n", ":sort /a/|w\n", ":sort /[/\n", ":sort i | !echo nope\n", ":9sort\n", ":6,2sort\n", ":sort 2\n"] {
            let before = (edit.text.clone(), edit.carets());
            run(&mut editor, &mut edit, line);
            assert!(editor.status.is_some(), "{line}");
            assert_eq!((edit.text.clone(), edit.carets()), before, "{line}");
        }
        run(&mut editor, &mut edit, ":%sort\n");
        assert_eq!(edit.text, "Alpha\nAlpha\nalpha\nend\nkeep\nzèbre\n尾");
    }
    #[test] fn numeric_and_pattern_sort_preserve_equal_rows_and_undo() {
        for (source,cmd,expected) in [
            ("a10\nz02\nb-1\nx\ny2\nd-10",":sort n\n","x\nd-10\nb-1\nz02\ny2\na10"),
            ("0xff\n0x01\n0x10",":sort x\n","0x01\n0x10\n0xff"),
            ("7\n11\n2",":sort! o\n","11\n7\n2"),
            ("z=b\na=c\nb=A",":sort i /=/\n","b=A\nz=b\na=c"),
            ("z3a\ny1b\nx2c",":sort r /[0-9]/\n","y1b\nx2c\nz3a"),
        ] {
            let mut edit=TextEdit::new(source); let mut editor=Editor::new(&edit);
            run(&mut editor,&mut edit,cmd); assert_eq!(edit.text,expected,"{cmd}");
            run(&mut editor,&mut edit,"u"); assert_eq!(edit.text,source);
        }
    }
    #[test] fn local_ex_sort_defaults_to_all_lines_and_preserves_exact_newlines() {
        for (source, expected) in [("z\na", "a\nz"), ("z\na\n", "\na\nz"), ("", ""), ("b\n\na", "\na\nb")] {
            let mut edit = TextEdit::new(source); edit.set_caret(0);
            let mut editor = Editor::new(&edit);
            run(&mut editor, &mut edit, ":sort\n");
            assert!(editor.status.is_none(), "{:?}", editor.status);
            assert_eq!(edit.text, expected);
            run(&mut editor, &mut edit, "u"); assert_eq!(edit.text, source);
        }
        let source = "z\n".repeat(10_001);
        let mut edit = TextEdit::new(&source); edit.set_caret(0);
        let mut editor = Editor::new(&edit);
        run(&mut editor, &mut edit, ":sort\n");
        assert!(editor.status.as_ref().is_some_and(|status| status.contains("limit")));
        assert_eq!(edit.text, source); assert_eq!(edit.focus, 0);
    }
    #[test] fn local_ex_addresses_validate_before_any_selection_or_text_changes() {
        let mut edit = TextEdit::new("one\ntwo\nthree\nfour"); edit.set_caret(0);
        let mut editor = Editor::new(&edit);
        run(&mut editor, &mut edit, ":3\n"); assert_eq!(edit.focus, 8);
        run(&mut editor, &mut edit, ":.-1,.delete\n"); assert_eq!(edit.text, "one\nfour");
        run(&mut editor, &mut edit, "u:%d\n"); assert_eq!(edit.text, "");
        run(&mut editor, &mut edit, ":undo\n"); assert_eq!(edit.text, "one\ntwo\nthree\nfour");
        for command in [":0d\n", ":9d\n", ":3,2d\n", ":1-2d\n", ":1+999999999d\n", ":delete!\n", ":d | !echo nope\n", ":1,2undo\n", ":y private\n", ":'<,'>d\n", ":source private\n", ":wq\n", ":!echo dangerous\n", ":%s/one/two/|w\n", ":g/one/d|!echo\n", ":g/one/source a\n", ":g/one/g/two/d\n", ":%s/one/\\=expr/\n", ":%s/one/two/c\n", ":%s/[/x/\n"] {
            let before = (edit.text.clone(), edit.anchor, edit.focus);
            run(&mut editor, &mut edit, command);
            assert!(editor.status.is_some(), "{command}"); assert_eq!((edit.text.clone(), edit.anchor, edit.focus), before, "{command}");
        }
    }
    #[test] fn live_search_cancel_restores_previous_matches_and_caret() {
        let mut edit=TextEdit::new("red café red café");edit.set_caret(0);
        let mut editor=Editor::new(&edit);
        run(&mut editor,&mut edit,"/red\n");let old=edit.carets();
        run(&mut editor,&mut edit,"?caf.");
        assert_eq!(editor.search_matches(&edit.text).0,vec![4..9,14..19]);
        run(&mut editor,&mut edit,"\x1b");
        assert_eq!(editor.search_matches(&edit.text).0,vec![0..3,10..13]);
        assert_eq!(old,edit.carets());
        run(&mut editor,&mut edit,":noh\n/caf");
        assert_eq!(editor.search_matches(&edit.text).0.len(),2);
        run(&mut editor,&mut edit,"\x1b");assert!(editor.search_matches(&edit.text).0.is_empty());
    }
    #[test] fn local_ex_substitutions_and_filtered_edits_are_undoable() {
        let original = "foo FOO\nbar foo\nfoo café\n";
        for (command,expected) in [
            (":s/foo/x/\n", "x FOO\nbar foo\nfoo café\n"),
            (":1,2s#(foo)#<\\1>&#gi\n", "<foo>foo <FOO>FOO\nbar <foo>foo\nfoo café\n"),
            (":%s/foo/a\\/b/g\n", "a/b FOO\nbar a/b\na/b café\n"),
            (":g/^foo/d\n", "bar foo\n"),
            (":v/^foo/d\n", "foo FOO\nfoo café"),
            (":g!/bar/s/foo/x/gi\n", "x x\nbar foo\nx café\n"),
            (":2,3global/foo/s//尾/\n", "foo FOO\nbar 尾\n尾 café\n"),
            (":%s/^/> /\n", "> foo FOO\n> bar foo\n> foo café\n> "),
        ] {
            let mut edit = TextEdit::new(original); edit.set_caret(0);
            let mut editor = Editor::new(&edit);
            run(&mut editor, &mut edit, command);
            assert!(editor.status.is_none(), "{command} {:?}", editor.status);
            assert_eq!(edit.text, expected,"{command}");
            run(&mut editor, &mut edit,"u"); assert_eq!(edit.text,original,"{command}");
        }
        assert!(transform::transform(&"a".repeat(300_000),0..=0,"/a+/&&&&/",None,"").is_err());
    }
    fn block(editor: &mut Editor, edit: &mut TextEdit) {
        editor.key(KeyEvent::new(KeyCode::Char('v'), KeyModifiers::CONTROL).into(), edit);
    }
    #[test] fn block_visual_exports_real_native_rectangles_and_cleans_up_on_escape() {
        let mut edit = TextEdit::new("abcd\n尾éxy\nz\n1234"); edit.set_caret(0);
        let mut editor = Editor::new(&edit);
        run(&mut editor, &mut edit, "l"); block(&mut editor, &mut edit);
        run(&mut editor, &mut edit, "ljjj");
        assert_eq!(editor.label(), "VISUAL BLOCK");
        assert_eq!(edit.selected_all(), "bc\néx\n23");
        assert_eq!(edit.carets().len(), 4);
        assert_eq!(edit.carets()[0], Caret::selection(16, 18));
        for caret in edit.carets() { assert!(edit.text.is_char_boundary(caret.anchor) && edit.text.is_char_boundary(caret.focus)); }
        run(&mut editor, &mut edit, "\u{1b}"); assert!(!edit.has_extra_carets()); assert_eq!(edit.selected_all(), "");
    }
    #[test] fn block_edit_native_cut_and_replace_labels_use_the_actual_engine_mode() {
        let mut edit = TextEdit::new("abcd\nefgh\nijkl"); edit.set_caret(0);
        let mut editor = Editor::new(&edit);
        block(&mut editor, &mut edit); run(&mut editor, &mut edit, "ljj");
        assert_eq!(edit.selected_all(), "ab\nef\nij");
        run(&mut editor, &mut edit, "d"); assert_eq!(edit.text, "cd\ngh\nkl"); assert!(!edit.has_extra_carets());
        run(&mut editor, &mut edit, "u"); assert_eq!(edit.text, "abcd\nefgh\nijkl");
        run(&mut editor, &mut edit, "gg0"); block(&mut editor, &mut edit); run(&mut editor, &mut edit, "ljj");
        edit.insert(""); // Rune's native rectangular cut edits all selected ranges.
        run(&mut editor, &mut edit, "\u{1b}"); assert_eq!(edit.text, "cd\ngh\nkl");
        run(&mut editor, &mut edit, "u"); assert_eq!(edit.text, "abcd\nefgh\nijkl");
        run(&mut editor, &mut edit, "gg0R"); assert_eq!(editor.label(), "REPLACE");
        run(&mut editor, &mut edit, "尾\u{1b}"); assert_eq!(edit.text, "尾bcd\nefgh\nijkl"); assert_eq!(editor.label(), "NORMAL");
    }
    #[test] fn block_insert_exports_engine_follower_carets_until_escape() {
        let mut edit = TextEdit::new("abcd\nefgh\nijkl"); edit.set_caret(0);
        let mut editor = Editor::new(&edit);
        block(&mut editor, &mut edit); run(&mut editor, &mut edit, "jjI");
        assert_eq!(editor.label(), "INSERT"); assert_eq!(edit.carets().len(), 3);
        run(&mut editor, &mut edit, "尾"); assert_eq!(edit.text, "尾abcd\n尾efgh\n尾ijkl"); assert_eq!(edit.carets().len(), 3);
        run(&mut editor, &mut edit, "\u{1b}"); assert!(!edit.has_extra_carets());
        run(&mut editor, &mut edit, "u"); assert_eq!(edit.text, "abcd\nefgh\nijkl");
    }
    #[test] fn command_history_is_prefix_filtered_direction_shared_and_restores_scratch_selection() {
        let mut edit = TextEdit::new("one café two café"); edit.set_caret(0);
        let mut editor = Editor::new(&edit);
        run(&mut editor, &mut edit, "/one\n/café\n?two\n/caf");
        editor.command.as_mut().unwrap().text.set_selection(1, 3);
        let before = (edit.text.clone(), edit.carets());
        editor.command_history(true);
        assert_eq!(editor.command.as_ref().unwrap().text.text, "café");
        editor.command_history(true); // Oldest prefix match stays selected.
        assert_eq!(editor.command.as_ref().unwrap().text.text, "café");
        editor.command_history(false);
        let command = editor.command.as_ref().unwrap();
        assert_eq!(command.text.text, "caf"); assert_eq!(command.text.carets(), vec![Caret::selection(1, 3)]);
        assert_eq!((edit.text.clone(), edit.carets()), before);
        run(&mut editor, &mut edit, "\u{1b}?"); editor.command_history(true);
        assert_eq!(editor.command.as_ref().unwrap().text.text, "two");
        editor.command_history(true); assert_eq!(editor.command.as_ref().unwrap().text.text, "café");
        editor.command.as_mut().unwrap().text.insert("X"); // Editing starts a new prefix search.
        editor.command_history(true); editor.command_history(false);
        assert_eq!(editor.command.as_ref().unwrap().text.text, "caféX");
    }
    #[test] fn ex_mark_addresses_use_engine_marks_offsets_and_pre_mutation_validation() {
        let mut edit = TextEdit::new("one\ncafé\nthree\nfour"); edit.set_caret(0);
        let mut editor = Editor::new(&edit);
        run(&mut editor, &mut edit, "jmajjmBgg:'a\n"); assert_eq!(edit.focus, 4);
        run(&mut editor, &mut edit, ":'a+1,'B-1y\nGp"); assert_eq!(edit.text, "one\ncafé\nthree\nfour\nthree");
        for command in [":'zdelete\n", ":'B,'adelete\n", ":'a-9delete\n", ":'a,'zdelete\n"] {
            let before = (edit.text.clone(), edit.carets()); run(&mut editor, &mut edit, command);
            assert!(editor.status.is_some(), "{command}"); assert_eq!((edit.text.clone(), edit.carets()), before);
        }
        run(&mut editor, &mut edit, ":'a,'Bdelete\n");
        assert_eq!(edit.text, "one\nthree"); assert!(editor.status.is_none());
        run(&mut editor, &mut edit, "u"); assert_eq!(edit.text, "one\ncafé\nthree\nfour\nthree");
        let mut fresh = Editor::new(&edit); run(&mut fresh, &mut edit, ":'adelete\n"); assert!(fresh.status.is_some());
    }
    #[test] fn visual_ex_prefills_engine_marks_and_remembers_them_after_escape() {
        let mut edit = TextEdit::new("one\ncafé\nthree\nfour"); edit.set_caret(0);
        let mut editor = Editor::new(&edit);
        run(&mut editor, &mut edit, "jVj:");
        assert_eq!(editor.command.as_ref().unwrap().text.text, "'<,'>");
        run(&mut editor, &mut edit, "d\n"); assert_eq!(edit.text, "one\nfour"); assert!(editor.status.is_none());
        assert_eq!(editor.mode(), VimMode::Normal);
        run(&mut editor, &mut edit, "u"); assert_eq!(edit.text, "one\ncafé\nthree\nfour");
        run(&mut editor, &mut edit, "ggVj\u{1b}:'<,'>j\n"); assert_eq!(edit.text, "one café\nthree\nfour");
    }
    #[test] fn ex_marks_follow_engine_text_adjustments_and_block_ranges_are_linewise() {
        let mut edit = TextEdit::new("one\ncafé\nthree"); edit.set_caret(0);
        let mut editor = Editor::new(&edit);
        run(&mut editor, &mut edit, "jma");
        run(&mut editor, &mut edit, "ggOnew\u{1b}:'a\n");
        assert_eq!(&edit.text[edit.focus..], "café\nthree");
        run(&mut editor, &mut edit, "gg0"); block(&mut editor, &mut edit);
        run(&mut editor, &mut edit, "jj:d\n");
        assert_eq!(edit.text, "three"); assert_eq!(editor.mode(), VimMode::Normal);
    }
    #[test] fn ex_registers_and_counts_share_engine_registers_without_shadow_edits() {
        let mut edit = TextEdit::new("one\ncafé\nthree\nfour\nfive"); edit.set_caret(0);
        let mut editor = Editor::new(&edit);
        run(&mut editor, &mut edit, ":1y a 2\n:3y A\nG\"ap");
        assert_eq!(edit.text, "one\ncafé\nthree\nfour\nfive\none\ncafé\nthree"); assert!(editor.status.is_none());
        run(&mut editor, &mut edit, ":1,2d b 2\n");
        assert_eq!(edit.text, "one\nfour\nfive\none\ncafé\nthree");
        run(&mut editor, &mut edit, "G\"bp");
        assert_eq!(edit.text, "one\nfour\nfive\none\ncafé\nthree\ncafé\nthree");
        run(&mut editor, &mut edit, ":1d _\n:1j 3\n");
        assert_eq!(edit.text, "four five one\ncafé\nthree\ncafé\nthree");
        run(&mut editor, &mut edit, ":u\n"); assert_eq!(edit.text, "four\nfive\none\ncafé\nthree\ncafé\nthree");
        run(&mut editor, &mut edit, ":1j! 2\n"); assert!(edit.text.starts_with("fourfive\n"));
    }
    #[test] fn ex_argument_refusals_leave_text_selection_and_registers_unchanged() {
        let mut edit = TextEdit::new("one\ncafé\nthree"); edit.set_caret(0);
        let mut editor = Editor::new(&edit);
        run(&mut editor, &mut edit, ":1y a\n");
        for command in [":d a 0\n", ":d a 999999999999999999999999999\n", ":d a 10001\n", ":2d a 3\n", ":y a 2 extra\n", ":y +\n", ":y *\n", ":y %\n", ":y /\n", ":y abc\n", ":j a\n", ":undo 2\n", ":d a 2 | quit\n", ":y -1\n"] {
            let before = (edit.text.clone(), edit.carets());
            run(&mut editor, &mut edit, command);
            assert!(editor.status.is_some(), "{command}"); assert_eq!((edit.text.clone(), edit.carets()), before, "{command}");
            assert_eq!(editor.store.registers.get(&Register::Named('a')).unwrap().value.to_string(), "one\n");
        }
        run(&mut editor, &mut edit, ":2y \"b\nG\"bp"); assert!(edit.text.ends_with("three\ncafé"));
    }
    #[test] fn oversized_ex_address_numbers_refuse_without_panicking_or_mutating() {
        let mut edit = TextEdit::new("one\ncafé\nthree"); edit.set_caret(0);
        let mut editor = Editor::new(&edit);
        run(&mut editor, &mut edit, ":1y a\n");
        for command in [":999999999999999999999999999d\n", ":1+999999999999999999999999999d\n", ":1;999999999999999999999999999d\n", ":1,-999999999999999999999999999d\n"] {
            let before = (edit.text.clone(), edit.carets());
            run(&mut editor, &mut edit, command);
            assert!(editor.status.is_some()); assert_eq!((edit.text.clone(), edit.carets()), before);
            assert_eq!(editor.store.registers.get(&Register::Named('a')).unwrap().value.to_string(), "one\n");
        }
        run(&mut editor, &mut edit, ":2d\n"); assert_eq!(edit.text, "one\nthree");
        run(&mut editor, &mut edit, "u"); assert_eq!(edit.text, "one\ncafé\nthree");
    }
    #[test] fn search_paint_uses_unicode_byte_ranges_without_changing_native_selection() {
        let mut edit = TextEdit::new("café 尾\ncafé"); edit.set_caret(0);
        let mut editor = Editor::new(&edit);
        run(&mut editor, &mut edit, "/caf.\n");
        let before = (edit.text.clone(), edit.carets());
        assert_eq!(editor.search_matches(&edit.text), (vec![0..5, 10..15], false));
        assert_eq!((edit.text.clone(), edit.carets()), before);
        assert_eq!(editor.search_matches("尾 café"), (vec![4..9], false));
        assert_eq!(editor.search_matches(&edit.text), (vec![0..5, 10..15], false));
        run(&mut editor, &mut edit, "/[\n"); assert_eq!(editor.search_matches(&edit.text), (vec![], false));
    }
    #[test] fn nohlsearch_is_local_inert_and_resumes_on_mature_repeat_or_word_search() {
        let mut edit = TextEdit::new("one two one"); edit.set_caret(0);
        let mut editor = Editor::new(&edit);
        run(&mut editor, &mut edit, "/one\n:noh\n");
        assert_eq!(editor.search_matches(&edit.text), (vec![], false));
        assert_eq!(editor.store.registers.get_last_search().to_string(), "one");
        let before = (edit.text.clone(), edit.carets());
        for command in [":1noh\n", ":nohlsearch!\n", ":nohlsearch extra\n"] {
            run(&mut editor, &mut edit, command); assert!(editor.status.is_some());
            assert_eq!((edit.text.clone(), edit.carets()), before);
        }
        run(&mut editor, &mut edit, "n"); assert_eq!(editor.search_matches(&edit.text).0, vec![0..3, 8..11]);
        run(&mut editor, &mut edit, ":nohl\n/\n"); assert_eq!(editor.search_matches(&edit.text).0.len(), 2);
        run(&mut editor, &mut edit, ":nohlsearch\ngg0*"); assert_eq!(editor.search_matches(&edit.text).0.len(), 2);
        assert!(Editor::new(&edit).search_matches(&edit.text).0.is_empty());
    }
    #[test] fn search_paint_is_bounded_and_never_invents_zero_width_selections() {
        let mut edit = TextEdit::new("a".repeat(5000)); edit.set_caret(0);
        let mut editor = Editor::new(&edit); run(&mut editor, &mut edit, "/a\n");
        let (ranges, limited) = editor.search_matches(&edit.text);
        assert_eq!(ranges.len(), 4096); assert!(limited);
        assert_eq!(editor.search_matches(&"a".repeat(1024 * 1024 + 1)), (vec![], true));
        run(&mut editor, &mut edit, "/^\n"); assert_eq!(editor.search_matches(&edit.text), (vec![], false));
    }
    #[test] fn ex_repeated_search_addresses_share_regex_and_wrap_at_line_boundaries() {
        let mut edit = TextEdit::new("café first café\nmiddle\ncafé last\ntail"); edit.set_caret(0);
        let mut editor = Editor::new(&edit);
        run(&mut editor, &mut edit, "/caf.\ngg0:\\/\n");
        assert_eq!(edit.focus, "café first café\nmiddle\n".len()); assert!(editor.status.is_none());
        run(&mut editor, &mut edit, ":\\/\n"); assert_eq!(edit.focus, 0);
        run(&mut editor, &mut edit, ":\\?\n"); assert_eq!(edit.focus, "café first café\nmiddle\n".len());
        run(&mut editor, &mut edit, ":\\/+1y a\nG\"ap");
        assert!(edit.text.ends_with("tail\nmiddle")); assert!(editor.status.is_none());
        assert_eq!(editor.store.registers.get_last_search().to_string(), "caf.");
    }
    #[test] fn ex_repeated_search_ranges_respect_comma_semicolon_and_refuse_atomically() {
        let mut edit = TextEdit::new("one\nhit\nthree\nhit\nlast"); edit.set_caret(0);
        let mut editor = Editor::new(&edit);
        run(&mut editor, &mut edit, "/hit\ngg:3,\\/d\n");
        assert!(editor.status.is_some()); assert_eq!(edit.text, "one\nhit\nthree\nhit\nlast"); assert_eq!(edit.focus, 0);
        run(&mut editor, &mut edit, ":3;\\/d\n"); assert_eq!(edit.text, "one\nhit\nlast");
        run(&mut editor, &mut edit, "u:1y a\n");
        for pattern in ["missing", "["] {
            run(&mut editor, &mut edit, &format!("/{pattern}\n"));
            let before = (edit.text.clone(), edit.carets());
            run(&mut editor, &mut edit, ":1;\\/d a\n");
            assert!(editor.status.is_some()); assert_eq!((edit.text.clone(), edit.carets()), before);
            assert_eq!(editor.store.registers.get(&Register::Named('a')).unwrap().value.to_string(), "one\n");
        }
        let mut fresh = Editor::new(&edit);
        run(&mut fresh, &mut edit, ":\\/d\n"); assert!(fresh.status.as_ref().unwrap().contains("no previous"));
    }
    #[test] fn native_multicaret_paste_preserves_insert_followers_for_the_next_engine_key() {
        let mut edit = TextEdit::new("abcd\nefgh\nijkl"); edit.set_caret(0);
        let mut editor = Editor::new(&edit);
        block(&mut editor, &mut edit); run(&mut editor, &mut edit, "jjI");
        edit.insert("尾"); // The actual native multicaret paste mutation.
        run(&mut editor, &mut edit, "!\u{1b}");
        assert_eq!(edit.text, "尾!abcd\n尾!efgh\n尾!ijkl");
        run(&mut editor, &mut edit, "u"); assert_eq!(edit.text, "abcd\nefgh\nijkl");
    }
    #[test] fn native_pointer_collapse_discards_stale_insert_followers_before_typing() {
        let mut edit = TextEdit::new("abcd\nefgh\nijkl"); edit.set_caret(0);
        let mut editor = Editor::new(&edit);
        block(&mut editor, &mut edit); run(&mut editor, &mut edit, "jjI");
        edit.set_caret(6);
        run(&mut editor, &mut edit, "!");
        assert_eq!(edit.text, "abcd\ne!fgh\nijkl"); assert_eq!(edit.carets().len(), 1);
    }
    #[test] fn native_insert_caret_groups_are_imported_in_full_with_unicode_byte_mapping() {
        let mut edit = TextEdit::new("café\n尾\nlast"); edit.set_caret(0);
        let mut editor = Editor::new(&edit); run(&mut editor, &mut edit, "i");
        edit.set_carets(Caret::caret(6), vec![Caret::caret(0), Caret::caret(10)]);
        run(&mut editor, &mut edit, "!");
        assert_eq!(edit.text, "!café\n!尾\n!last"); assert_eq!(edit.carets().len(), 3);
    }
    #[test] fn native_selected_insert_escape_never_deletes_or_keeps_stale_block_followers() {
        let mut edit = TextEdit::new("abcd\nefgh\nijkl"); edit.set_caret(0);
        let mut editor = Editor::new(&edit);
        block(&mut editor, &mut edit); run(&mut editor, &mut edit, "jjI");
        edit.set_selection(7, 5);
        run(&mut editor, &mut edit, "\u{1b}");
        assert_eq!(edit.text, "abcd\nefgh\nijkl"); assert_eq!(edit.carets().len(), 1);
        run(&mut editor, &mut edit, "x"); assert_eq!(edit.text, "abcd\nfgh\nijkl");
    }
    #[test] fn command_history_is_bounded_ephemeral_and_never_executes_on_recall() {
        let mut edit = TextEdit::new("one\ntwo"); edit.set_caret(0);
        let mut editor = Editor::new(&edit);
        run(&mut editor, &mut edit, ":!never-execute\n");
        for i in 0..105 { run(&mut editor, &mut edit, &format!("/missing{i}\n")); }
        assert_eq!(editor.search_history.len(), 100); assert_eq!(editor.search_history[0], "missing5");
        run(&mut editor, &mut edit, "/missing104\n/\n/cancelled\u{1b}/");
        editor.command.as_mut().unwrap().text.insert(&"x".repeat(4097));
        run(&mut editor, &mut edit, "\n:"); editor.command_history(true);
        assert_eq!(editor.command.as_ref().unwrap().text.text, "!never-execute");
        assert_eq!(edit.text, "one\ntwo"); assert!(editor.status.is_none());
        run(&mut editor, &mut edit, "\n"); assert!(editor.status.is_some()); assert_eq!(edit.text, "one\ntwo");
        assert_eq!(editor.ex_history.len(), 1); assert_eq!(editor.search_history.len(), 100);
        let mut replacement = Editor::new(&edit);
        run(&mut replacement, &mut edit, "/"); replacement.command_history(true);
        assert_eq!(replacement.command.as_ref().unwrap().text.text, "");
    }
}
