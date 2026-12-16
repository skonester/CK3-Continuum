//! Who holds what, who answers to whom, and which culture each person has.
//! Ported from ck3-save-updater's land.py, realms.py and cultures.py, copyright (c) 2026 Dustin Darcy.
use super::super::Result;
use super::text::{Block, State, capture, match_brace, number, re, string};
use memchr::memmem;
use std::collections::{BTreeSet, HashMap, HashSet};

pub struct Title<'a> {
    pub key: Option<&'a [u8]>,
    pub holder: Option<&'a [u8]>,
    liege: Option<&'a [u8]>,
}
/// One save's titles, realms, capitals and first names.
pub struct Land<'a> {
    pub titles: HashMap<&'a [u8], Title<'a>>,
    pub by_key: HashMap<&'a [u8], &'a [u8]>,
    pub capital: HashMap<&'a [u8], &'a [u8]>,
    pub player: Option<&'a [u8]>,
    names: HashMap<&'a [u8], &'a [u8]>,
    /// Vassal to the lieges his contracts name.
    contracts: HashMap<&'a [u8], BTreeSet<&'a [u8]>>,
    /// Ruler to the holder of his primary title's de facto liege title.
    title_lieges: HashMap<&'a [u8], Option<&'a [u8]>>,
}
impl<'a> Land<'a> {
    pub fn new(s: &'a State) -> Result<Self> {
        let g = &s.g[..];
        let mut titles = HashMap::new();
        let mut by_key = HashMap::new();
        for e in s.records("landed_titles/landed_titles")? {
            let Some(id) = e.id(g) else { continue };
            // A title's own fields come first.
            let text = &g[e.open..e.close.min(e.open + 4096)];
            let title = Title {
                key: capture(re!(r#"\n\t(?:type=[^\s=]*\t)?key="?([\w\-']+)"#), text),
                holder: capture(re!(r#"\n\t(?:type=[^\s=]*\t)?holder="?([\w\-']+)"#), text),
                liege: capture(
                    re!(r#"\n\t(?:type=[^\s=]*\t)?de_facto_liege="?([\w\-']+)"#),
                    text,
                ),
            };
            if let Some(key) = title.key {
                by_key.insert(key, id);
            }
            titles.insert(id, title);
        }
        let mut contracts: HashMap<&[u8], BTreeSet<&[u8]>> = HashMap::new();
        for section in ["vassal_contracts/active", "vassal_contracts/database"] {
            for e in s.records(section)? {
                let text = e.text(g);
                if let Some(vassal) = capture(re!(r"[\n\t ]vassal=(\d+)"), text) {
                    contracts
                        .entry(vassal)
                        .or_default()
                        .extend(capture(re!(r"[\n\t ]liege=(\d+)"), text));
                }
            }
        }
        let (mut capital, mut names, mut title_lieges) =
            (HashMap::new(), HashMap::new(), HashMap::new());
        for e in s.records("living")? {
            let Some(id) = e.id(g) else { continue };
            let text = e.text(g);
            if let Some(title) = capture(re!(r"\brealm_capital=(\d+)"), text) {
                capital.insert(id, title);
            }
            if let Some(name) = capture(re!(r#"\n\tfirst_name="([^"]*)""#), text) {
                names.insert(id, name);
            }
            let primary = capture(re!(r"\n\t\tdomain=\{([^}]*)\}"), text)
                .and_then(|d| d.split(u8::is_ascii_whitespace).find(|t| !t.is_empty()))
                .and_then(|t| titles.get(t))
                .filter(|t| t.holder == Some(id));
            if let Some(liege) = primary.and_then(|t| t.liege) {
                title_lieges.insert(id, titles.get(liege).and_then(|t| t.holder));
            }
        }
        Ok(Self {
            titles,
            by_key,
            capital,
            player: capture(re!(r"currently_played_characters=\{\s*(\d+)"), g),
            names,
            contracts,
            title_lieges,
        })
    }
    pub fn holder_of(&self, key: &[u8]) -> Option<&'a [u8]> {
        self.titles.get(self.by_key.get(key)?)?.holder
    }
    fn who(&self, character: &[u8]) -> String {
        match self.names.get(character) {
            Some(name) => format!("{} ({})", string(name), string(character)),
            None => string(character),
        }
    }
    fn liege(&self, character: &[u8]) -> Option<&'a [u8]> {
        self.contracts
            .get(character)
            .and_then(|l| l.first().copied())
            .or_else(|| self.title_lieges.get(character).copied().flatten())
    }
    /// The top of the chain of lieges; a cycle stops where it closes.
    pub fn top_liege(&self, character: &'a [u8]) -> &'a [u8] {
        let mut seen = HashSet::new();
        let mut at = character;
        while seen.insert(at) {
            match self.liege(at) {
                Some(up) if up != at => at = up,
                _ => break,
            }
        }
        at
    }
    /// The player and everyone who answers to them.
    fn realm(&self) -> HashSet<&'a [u8]> {
        let mut vassals: HashMap<&[u8], Vec<&'a [u8]>> = HashMap::new();
        for (vassal, lieges) in &self.contracts {
            for liege in lieges {
                vassals.entry(liege).or_default().push(vassal);
            }
        }
        for (vassal, liege) in &self.title_lieges {
            if let Some(liege) = liege {
                vassals.entry(liege).or_default().push(vassal);
            }
        }
        let mut seen = HashSet::new();
        let mut todo: Vec<_> = self.player.into_iter().collect();
        while let Some(c) = todo.pop() {
            if seen.insert(c) {
                todo.extend(vassals.get(c).into_iter().flatten());
            }
        }
        seen
    }
}
pub struct Lost {
    pub title: String,
    pub held_by: String,
    pub now_held_by: String,
}
/// Titles the player's realm held in `before` that someone outside it holds in `after`.
pub fn land_lost(before: &Land, after: &Land) -> Vec<Lost> {
    let (old, new) = (before.realm(), after.realm());
    let mut out = Vec::new();
    for (key, id) in &before.by_key {
        let Some(held) = before.titles[id].holder.filter(|h| old.contains(h)) else {
            continue;
        };
        if let Some(now) = after.holder_of(key).filter(|h| !new.contains(h)) {
            out.push(Lost {
                title: string(key),
                held_by: before.who(held),
                now_held_by: after.who(now),
            });
        }
    }
    out.sort_by(|a, b| a.title.cmp(&b.title));
    out
}

pub fn own_culture(text: &[u8]) -> Option<&[u8]> {
    capture(re!(r"\n\tculture=(\d+)"), text)
}
/// A living person has their own culture, or else their house head's.
pub struct Cultures<'a> {
    g: &'a [u8],
    pub living: Vec<(&'a [u8], Block)>,
    heads: HashMap<&'a [u8], Option<&'a [u8]>>,
    people: HashMap<&'a [u8], Block>,
}
impl<'a> Cultures<'a> {
    pub fn new(s: &'a State) -> Result<Self> {
        let g = &s.g[..];
        let mut heads = HashMap::new();
        for e in s.records("dynasties/dynasty_house")? {
            heads
                .entry(e.key(g))
                .or_insert_with(|| capture(re!(r"head_of_house=(\d+)"), e.text(g)));
        }
        let mut people = HashMap::new();
        let mut living = Vec::new();
        for section in ["living", "dead_unprunable", "characters/dead_prunable"] {
            for e in s.records(section)? {
                if section == "living" && !people.contains_key(e.key(g)) {
                    living.push((e.key(g), e));
                }
                people.entry(e.key(g)).or_insert(e);
            }
        }
        Ok(Self {
            g,
            living,
            heads,
            people,
        })
    }
    pub fn of(&self, person: &Block) -> Option<&'a [u8]> {
        let text = person.text(self.g);
        own_culture(text).or_else(|| {
            let house = capture(re!(r"\n\tdynasty_house=(\d+)"), text)?;
            let head = (*self.heads.get(house)?)?;
            own_culture(self.people.get(head)?.text(self.g))
        })
    }
}

/// The `government=` inside a character's `landed_data`, or "none".
pub fn government(character: &[u8]) -> &[u8] {
    landed_government(character).unwrap_or(b"none")
}
fn landed_government(character: &[u8]) -> Option<&[u8]> {
    let start = re!(r"\blanded_data=\{").find(character)?.end();
    let end = match_brace(character, start - 1, character.len()).ok()?;
    capture(re!(r#"\bgovernment="?(\w+)"#), &character[start..end])
}

pub struct Culture<'a> {
    pub block: Block,
    pub id: &'a [u8],
    pub template: Option<&'a [u8]>,
    /// The latest era the culture has reached, as an index into ERAS.
    pub era: Option<usize>,
    /// Innovation and whether it is discovered.
    pub innovations: HashMap<&'a [u8], bool>,
    /// Where the innovation list ends, when the culture has one.
    pub list_end: Option<usize>,
}
pub const ERAS: [&str; 4] = [
    "culture_era_tribal",
    "culture_era_early_medieval",
    "culture_era_high_medieval",
    "culture_era_late_medieval",
];
fn complete(m: &regex::bytes::Captures) -> bool {
    m.get(2)
        .and_then(|p| number::<f64>(p.as_bytes()))
        .is_some_and(|p| p >= 100.0)
}
pub fn cultures(s: &State) -> Result<Vec<Culture<'_>>> {
    let g = &s.g[..];
    let mut out = Vec::new();
    for e in s.records("culture_manager/cultures")? {
        let text = e.text(g);
        let mut era = None;
        if let Some(m) = re!(r"culture_era_data=\{").find(text) {
            let end = match_brace(text, m.end() - 1, text.len())?;
            for m in re!(r#"type="?(culture_era_[a-z_]+)"?\s*(?:progress=([\d.]+))?"#)
                .captures_iter(&text[m.end()..end])
                .filter(complete)
            {
                era = era.max(ERAS.iter().position(|e| *e.as_bytes() == m[1]));
            }
        }
        let mut innovations = HashMap::new();
        let mut list_end = None;
        if let Some(at) = memmem::find(text, b"culture_innovation={") {
            let start = at + b"culture_innovation={".len();
            let end = match_brace(text, start - 1, text.len())?;
            for m in re!(
                r#"\{\s*type="?([a-z0-9_]*innovation_[a-z_0-9]+)"?\s*(?:progress=([\d.]+))?"#
            )
            .captures_iter(&text[start..end])
            {
                innovations.insert(m.get(1).unwrap().as_bytes(), complete(&m));
            }
            list_end = Some(e.open + end);
        }
        out.push(Culture {
            block: e,
            id: e.key(g),
            template: capture(re!(r#"culture_template="?([a-z_0-9]+)"#), text),
            era,
            innovations,
            list_end,
        });
    }
    Ok(out)
}
