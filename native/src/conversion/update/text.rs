//! Byte-level access to a gamestate: find blocks, read fields, and apply edits.
//! Ported from ck3-save-updater's gamestate.py, copyright (c) 2026 Dustin Darcy.
use super::super::{Result, fail};
use memchr::{memchr3, memmem};
use std::collections::HashMap;

/// A compiled ASCII byte pattern, built once per call site.
macro_rules! re {
    ($pattern:literal) => {{
        static PATTERN: std::sync::LazyLock<regex::bytes::Regex> = std::sync::LazyLock::new(|| {
            regex::bytes::Regex::new(concat!("(?-u)", $pattern)).unwrap()
        });
        &*PATTERN
    }};
}
pub(super) use re;

/// The id the game writes for "none".
pub const NONE: &[u8] = b"4294967295";

#[derive(Clone, Copy, Debug)]
pub struct Block {
    key: (usize, usize),
    pub open: usize,
    pub close: usize,
}
impl Block {
    /// The key as written; empty for an anonymous list item.
    pub fn key<'a>(&self, g: &'a [u8]) -> &'a [u8] {
        &g[self.key.0..self.key.1]
    }
    pub fn id<'a>(&self, g: &'a [u8]) -> Option<&'a [u8]> {
        let key = self.key(g);
        digits(key).then_some(key)
    }
    /// The block from its opening brace up to, but not including, its closing brace.
    pub fn text<'a>(&self, g: &'a [u8]) -> &'a [u8] {
        &g[self.open..self.close]
    }
}

pub fn digits(b: &[u8]) -> bool {
    !b.is_empty() && b.iter().all(u8::is_ascii_digit)
}
pub fn string(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

/// A key that is literally `}`: the game writes `}=id` for a mod's character named so.
fn brace_is_key(g: &[u8], at: usize, end: usize) -> bool {
    g[at + 1..end]
        .iter()
        .find(|b| !b.is_ascii_whitespace())
        .is_some_and(|b| *b == b'=')
}
fn string_end(g: &[u8], at: usize, end: usize) -> Option<usize> {
    let mut i = at + 1;
    while i < end {
        match g[i] {
            b'\\' => i += 2,
            b'"' => return Some(i + 1),
            _ => i += 1,
        }
    }
    None
}
/// The closing brace that matches the opening brace at `open`.
pub fn match_brace(g: &[u8], open: usize, end: usize) -> Result<usize> {
    let mut depth = 0usize;
    let mut i = open;
    while let Some(offset) = g.get(i..end).and_then(|s| memchr3(b'{', b'}', b'"', s)) {
        i += offset;
        match g[i] {
            b'"' => {
                i = string_end(g, i, end).unwrap_or(i + 1);
                continue;
            }
            b'{' => depth += 1,
            _ if depth > 0 && brace_is_key(g, i, end) => {}
            _ => {
                depth = depth
                    .checked_sub(1)
                    .ok_or_else(|| fail("unbalanced block"))?;
                if depth == 0 {
                    return Ok(i);
                }
            }
        }
        i += 1;
    }
    Err(fail("unclosed block"))
}
fn key_before(g: &[u8], open: usize, floor: usize) -> (usize, usize) {
    let mut i = open;
    while i > floor && g[i - 1].is_ascii_whitespace() {
        i -= 1;
    }
    if i == floor || g[i - 1] != b'=' {
        return (open, open);
    }
    i -= 1;
    while i > floor && matches!(g[i - 1], b' ' | b'\t') {
        i -= 1;
    }
    let end = i;
    while i > floor && !g[i - 1].is_ascii_whitespace() && !b"{}=".contains(&g[i - 1]) {
        i -= 1;
    }
    (i, end)
}
/// The direct child blocks of `g[start..end]`; scalar children are skipped.
pub fn blocks(g: &[u8], start: usize, end: usize) -> Result<Vec<Block>> {
    let mut out = Vec::new();
    let mut i = start;
    while let Some(offset) = g.get(i..end).and_then(|s| memchr3(b'{', b'}', b'"', s)) {
        i += offset;
        match g[i] {
            b'"' => i = string_end(g, i, end).unwrap_or(i + 1),
            b'}' if brace_is_key(g, i, end) => i += 1,
            b'}' => return Err(fail("unbalanced block")),
            _ => {
                let close = match_brace(g, i, end)?;
                out.push(Block {
                    key: key_before(g, i, start),
                    open: i,
                    close,
                });
                i = close + 1;
            }
        }
    }
    Ok(out)
}

/// One gamestate with its top-level sections indexed.
pub struct State {
    pub g: Vec<u8>,
    top: HashMap<Vec<u8>, Block>,
}
impl State {
    pub fn new(g: Vec<u8>) -> Result<Self> {
        let head = re!(r"(?m)^([A-Za-z_][\w.]*)[ \t]*=[ \t]*\{");
        let mut top = HashMap::new();
        let mut at = 0;
        while let Some(m) = head.captures_at(&g, at) {
            let open = m.get(0).unwrap().end() - 1;
            let close = match_brace(&g, open, g.len())?;
            let key = m.get(1).unwrap();
            top.entry(key.as_bytes().to_vec()).or_insert(Block {
                key: (key.start(), key.end()),
                open,
                close,
            });
            at = close + 1;
        }
        Ok(Self { g, top })
    }
    /// `a/b`: block `b` directly inside the first top-level section `a`.
    pub fn locate(&self, path: &str) -> Result<Option<Block>> {
        let mut parts = path.split('/');
        let Some(mut block) = parts
            .next()
            .and_then(|p| self.top.get(p.as_bytes()))
            .copied()
        else {
            return Ok(None);
        };
        for part in parts {
            let children = blocks(&self.g, block.open + 1, block.close)?;
            match children.iter().find(|b| b.key(&self.g) == part.as_bytes()) {
                Some(child) => block = *child,
                None => return Ok(None),
            }
        }
        Ok(Some(block))
    }
    /// The keyed records of a database; empty when the database is absent.
    pub fn records(&self, path: &str) -> Result<Vec<Block>> {
        let Some(b) = self.locate(path)? else {
            return Ok(Vec::new());
        };
        let mut out = blocks(&self.g, b.open + 1, b.close)?;
        out.retain(|e| !e.key(&self.g).is_empty());
        Ok(out)
    }
    pub fn by_key(&self, path: &str) -> Result<HashMap<&[u8], Block>> {
        Ok(self
            .records(path)?
            .into_iter()
            .map(|e| (e.key(&self.g), e))
            .collect())
    }
    /// The first unused row index. Ids carry a generation in the high byte, and the
    /// game drops a row whose low 24 bits are already taken.
    pub fn next_index(&self, path: &str) -> Result<u32> {
        let mut highest = 0;
        for e in self.records(path)? {
            if let Some(id) = e.id(&self.g).and_then(number::<u32>) {
                highest = highest.max(id & 0xFF_FFFF);
            }
        }
        Ok(highest + 1)
    }
    /// Every province's holding: (province record, start of the holding's body, its end).
    pub fn holdings(&self) -> Result<Vec<Holding<'_>>> {
        let g = &self.g;
        let mut out = Vec::new();
        for province in self.records("provinces")? {
            let Some(id) = province.id(g) else { continue };
            if let Some(at) = memmem::find(province.text(g), b"\n\t\tholding={") {
                let start = province.open + at + b"\n\t\tholding={".len();
                let end = match_brace(g, start - 1, g.len())?;
                out.push(Holding {
                    province,
                    id,
                    start,
                    body: &g[start..end],
                });
            }
        }
        Ok(out)
    }
}
pub struct Holding<'a> {
    pub province: Block,
    pub id: &'a [u8],
    pub start: usize,
    pub body: &'a [u8],
}
impl Holding<'_> {
    /// Just past the holding's `type=` line, where the game writes its district slots.
    pub fn after_type(&self) -> usize {
        self.start
            + re!(r#"\n\t\t\ttype="?\w+"?"#)
                .find(self.body)
                .map_or(0, |m| m.end())
    }
}

pub fn number<T: std::str::FromStr>(b: &[u8]) -> Option<T> {
    std::str::from_utf8(b).ok()?.parse().ok()
}
pub fn capture<'a>(pattern: &regex::bytes::Regex, text: &'a [u8]) -> Option<&'a [u8]> {
    pattern
        .captures(text)
        .and_then(|m| m.get(1))
        .map(|m| m.as_bytes())
}
/// The span of `key=value`'s value at the block's own top level, quotes excluded.
pub fn field(text: &[u8], key: &str) -> Option<(usize, usize)> {
    let line = memchr::memchr(b'\n', text)?;
    let first = text[line + 1..]
        .iter()
        .position(|b| !b.is_ascii_whitespace())?
        + line
        + 1;
    let mut needle = text[line..first].to_vec();
    needle.extend_from_slice(key.as_bytes());
    needle.push(b'=');
    for at in memmem::find_iter(text, &needle) {
        let mut start = at + needle.len();
        if text.get(start) == Some(&b'"') {
            start += 1;
        }
        let len = text[start..]
            .iter()
            .position(|b| b.is_ascii_whitespace() || *b == b'"')
            .unwrap_or(text.len() - start);
        if len > 0 {
            return Some((start, start + len));
        }
    }
    None
}
pub fn field_value<'a>(text: &'a [u8], key: &str) -> Option<&'a [u8]> {
    field(text, key).map(|(a, b)| &text[a..b])
}

#[derive(Default)]
pub struct Edits(Vec<(usize, usize, Vec<u8>)>);
impl Edits {
    pub fn replace(&mut self, start: usize, end: usize, text: impl Into<Vec<u8>>) {
        self.0.push((start, end, text.into()));
    }
    pub fn insert(&mut self, at: usize, text: impl Into<Vec<u8>>) {
        self.replace(at, at, text);
    }
    /// Adds rows to the end of `section/database`, creating the section when absent.
    pub fn append_rows(&mut self, state: &State, section: &str, rows: &str) -> Result<()> {
        if rows.is_empty() {
            return Ok(());
        }
        match state.locate(&format!("{section}/database"))? {
            Some(b) => self.insert(b.close, format!("{rows}\t")),
            None => self.insert(
                state.g.len(),
                format!("{section}={{\n\tdatabase={{\n{rows}\t}}\n}}\n"),
            ),
        }
        Ok(())
    }
    pub fn apply(mut self, g: &[u8]) -> Result<State> {
        self.0.sort_by_key(|e| (e.0, e.1));
        let grown: usize = self.0.iter().map(|e| e.2.len()).sum();
        let mut out = Vec::with_capacity(g.len() + grown);
        let mut at = 0;
        for (start, end, text) in &self.0 {
            if *start < at || end < start || *end > g.len() {
                return Err(fail("overlapping edits in the 1.21 update"));
            }
            out.extend_from_slice(&g[at..*start]);
            out.extend_from_slice(text);
            at = *end;
        }
        out.extend_from_slice(&g[at..]);
        State::new(out)
    }
}
