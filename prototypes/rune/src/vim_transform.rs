//! Line-local Ex operations. Parse everything before making a single undoable
//! change. A global body is data, never sent back through a command dispatcher.
use regex::{Regex, RegexBuilder};

const MAX_BYTES: usize = 1024 * 1024;
const LIMIT: &str = "Vim Ex: local edit limit exceeded; no changes applied.";
const SYNTAX: &str = "Vim Ex: use s/pattern/replacement/[giI] or g/pattern/d (or a substitution).";

fn split(value: &str, delimiter: char) -> Option<(&str, &str)> {
    let mut iter = value.char_indices();
    while let Some((i, ch)) = iter.next() {
        if ch == delimiter { return Some((&value[..i], &value[i+1..])); }
        if ch == '\\' { iter.next(); }
    }
    None
}

fn pattern(value: &str, previous: &str, insensitive: bool) -> Result<Regex, String> {
    let value = if value.is_empty() { previous } else { value };
    if value.is_empty() { return Err("Vim Ex: no previous search pattern.".into()); }
    let value = if insensitive { format!("(?i:{value})") } else { value.into() };
    RegexBuilder::new(&value).size_limit(MAX_BYTES).build().map_err(|e| format!("Vim Ex: {e}"))
}

enum Part { Literal(String), Group(usize) }
struct Substitution { re: Regex, parts: Vec<Part>, all: bool }

impl Substitution {
    fn parse(args: &str, previous: &str) -> Result<Self, String> {
        let delimiter = args.chars().next().filter(|c| matches!(c, '/'|'#'|'@'|':'|';'|'~')).ok_or(SYNTAX)?;
        let (query, rest) = split(&args[1..], delimiter).ok_or(SYNTAX)?;
        let (replacement, flags) = split(rest, delimiter).unwrap_or((rest, ""));
        if !flags.trim_end().chars().all(|c| matches!(c, 'g'|'i'|'I')) || flags.contains('i') && flags.contains('I') {
            return Err(SYNTAX.into());
        }
        let re = pattern(query, previous, flags.contains('i'))?;
        let mut parts = vec![];
        let mut literal = String::new();
        let mut chars = replacement.chars();
        while let Some(ch) = chars.next() {
            let group = match ch {
                '&' => 0,
                '\\' => match chars.next().ok_or(SYNTAX)? {
                    n @ '0'..='9' => (n as u8 - b'0') as usize,
                    'r'|'n' => { literal.push('\n'); continue; }
                    't' => { literal.push('\t'); continue; }
                    c if c == delimiter || matches!(c, '\\'|'&'|'|') => { literal.push(c); continue; }
                    _ => return Err(SYNTAX.into()),
                },
                '|' => return Err(SYNTAX.into()),
                _ => { literal.push(ch); continue; }
            };
            if group >= re.captures_len() { return Err("Vim Ex: missing capture group.".into()); }
            if !literal.is_empty() { parts.push(Part::Literal(std::mem::take(&mut literal))); }
            parts.push(Part::Group(group));
        }
        if !literal.is_empty() { parts.push(Part::Literal(literal)); }
        Ok(Self { re, parts, all: flags.contains('g') })
    }

    fn replace(&self, line: &str, out: &mut String, budget: &mut usize) -> Result<bool, String> {
        let mut start = 0;
        let mut changed = false;
        for caps in self.re.captures_iter(line) {
            let hit = caps.get(0).unwrap();
            // Repeated greedy searches can rescan the remaining suffix. Bound
            // the cumulative input as well as actual expanded capture bytes.
            *budget = budget.checked_sub(line.len()-start + self.parts.len()+1).ok_or(LIMIT)?;
            out.push_str(&line[start..hit.start()]);
            for part in &self.parts {
                let piece = match part {
                    Part::Literal(value) => value.as_str(),
                    Part::Group(i) => caps.get(*i).map_or("", |m|m.as_str()),
                };
                if out.len()+piece.len() > MAX_BYTES { return Err(LIMIT.into()); }
                out.push_str(piece);
            }
            changed = true;
            start = hit.end();
            if !self.all { break; }
        }
        out.push_str(&line[start..]);
        Ok(changed)
    }
}

pub(super) struct Edit { pub text: String, pub caret: usize, pub search: String }

pub(super) fn transform(text: &str, range: std::ops::RangeInclusive<usize>, args: &str,
    invert: Option<bool>, previous: &str) -> Result<Edit, String> {
    if text.len() > MAX_BYTES || range.end() - range.start() >= 10_000 { return Err(LIMIT.into()); }
    let (filter, sub) = if let Some(invert) = invert {
        let (query, command) = split(args.strip_prefix('/').ok_or(SYNTAX)?, '/').ok_or(SYNTAX)?;
        let re = pattern(query, previous, !query.is_empty() && !query.chars().any(char::is_uppercase))?;
        let command = command.trim_start();
        let sub = if matches!(command.trim_end(), "d"|"del"|"delete") { None } else {
            let args = command.strip_prefix("substitute").or_else(|| command.strip_prefix('s')).ok_or(SYNTAX)?;
            Some(Substitution::parse(args, re.as_str())?)
        };
        (Some((re,invert)), sub)
    } else { (None, Some(Substitution::parse(args, previous)?)) };
    let search = sub.as_ref().map(|s| &s.re).or_else(||filter.as_ref().map(|f| &f.0)).ok_or(SYNTAX)?.as_str().to_string();
    let mut out = String::with_capacity(text.len());
    let mut budget = 32 * MAX_BYTES;
    let mut emitted = false;
    let mut caret = None;
    for (i,line) in text.split('\n').enumerate() {
        let selected = range.contains(&i) && filter.as_ref().is_none_or(|(re,invert)|re.is_match(line) != *invert);
        if selected && sub.is_none() {
            caret = Some(out.len()+usize::from(emitted));
            continue;
        }
        if emitted { out.push('\n'); }
        emitted = true;
        if selected && let Some(sub) = &sub {
            let at = out.len();
            if sub.replace(line, &mut out, &mut budget)? { caret = Some(at); }
        } else { out.push_str(line); }
        if out.len() > MAX_BYTES { return Err(LIMIT.into()); }
    }
    let mut caret = caret.ok_or("Vim Ex: pattern not found.")?;
    if caret > out.len() { caret = out.rfind('\n').map_or(0, |n|n+1); }
    Ok(Edit { text: out, caret, search })
}
