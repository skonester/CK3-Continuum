//! Fills what CK3's own 1.21 conversion leaves empty, from a fresh 1.21 game.
//! Ported from ck3-save-updater's carry_1_21.py and lost_land.py, copyright (c) 2026 Dustin Darcy.
use super::super::Result;
use super::{
    Report,
    map::GameMap,
    realm::{Cultures, ERAS, Land, cultures, government, land_lost},
    text::{Edits, NONE, State, capture, field_value, match_brace, number, re, string},
};
use memchr::memmem;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

struct TitleRow<'a> {
    open: usize,
    head: &'a [u8],
    key: &'a [u8],
    kind: Option<&'a [u8]>,
    government: Option<&'a [u8]>,
}
fn title_rows(s: &State) -> Result<Vec<TitleRow<'_>>> {
    let g = &s.g[..];
    let living = s.by_key("living")?;
    Ok(s.records("landed_titles/landed_titles")?
        .into_iter()
        .map(|e| {
            let head = &g[e.open..e.close.min(e.open + 400)];
            TitleRow {
                open: e.open,
                head,
                key: capture(re!(r#"\bkey="?([\w\-']+)"#), head).unwrap_or_default(),
                kind: capture(re!(r#"\btype="?(\w*)"?"#), head),
                government: field_value(e.text(g), "holder")
                    .and_then(|h| living.get(h))
                    .map(|c| government(c.text(g))),
            }
        })
        .collect())
}
/// `c_nf_saxon` -> `c_nf_`
fn pattern(key: &[u8]) -> Vec<u8> {
    let parts: Vec<_> = key.split(|b| *b == b'_').take(2).collect();
    [&parts.join(&b'_')[..], b"_"].concat()
}
/// The one type every title in a group has, when the group is large enough to trust.
fn shared<'a, K: std::hash::Hash + Eq>(groups: HashMap<K, Vec<&'a [u8]>>) -> HashMap<K, &'a [u8]> {
    groups
        .into_iter()
        .filter(|(_, types)| types.len() >= 10 && types.iter().all(|t| *t == types[0]))
        .map(|(key, types)| (key, types[0]))
        .collect()
}
/// Title types the conversion leaves empty: by the key's prefix, which is the game's own rule
/// (common/title_types), else from what decides them in a fresh game.
pub fn title_types(
    s: &State,
    reference: &State,
    prefixes: &HashMap<String, String>,
    report: &mut Report,
) -> Result<Option<State>> {
    let (mut by_pattern, mut by_government) = (HashMap::new(), HashMap::new());
    for row in title_rows(reference)? {
        let Some(kind) = row.kind.filter(|k| !k.is_empty()) else {
            continue;
        };
        by_pattern
            .entry(pattern(row.key))
            .or_insert_with(Vec::new)
            .push(kind);
        if let Some(government) = row.government {
            by_government
                .entry(government)
                .or_insert_with(Vec::new)
                .push(kind);
        }
    }
    let by_pattern = shared(by_pattern);
    let mut by_government = shared(by_government);
    by_government.retain(|_, kind| *kind != b"title_type_default_static");
    let mut edits = Edits::default();
    for row in title_rows(s)? {
        if row.kind != Some(b"") {
            continue;
        }
        let kind = capture(re!(r"^(?:x_)?(?:[bcdkeh]_)?([a-z]+)_"), row.key)
            .and_then(|prefix| prefixes.get(&string(prefix)))
            .map(|kind| kind.as_bytes());
        let kind = kind
            .as_ref()
            .or_else(|| by_pattern.get(&pattern(row.key)))
            .or_else(|| by_government.get(row.government?));
        let at = re!(r#"\btype=((?:"")?)\s"#)
            .captures(row.head)
            .and_then(|m| m.get(1));
        match (kind, at) {
            (Some(kind), Some(m)) => {
                edits.replace(row.open + m.start(), row.open + m.end(), *kind);
                report.edited += 1;
            }
            _ => report.left("titles", "nothing in a fresh game decides the type"),
        }
    }
    (report.edited > 0).then(|| edits.apply(&s.g)).transpose()
}

/// Decision cooldowns left without a decision.
pub fn empty_cooldowns(s: &State, report: &mut Report) -> Result<Option<State>> {
    let g = &s.g[..];
    let mut edits = Edits::default();
    for m in re!(r"\bdecision_cooldowns=\{").find_iter(g) {
        let end = match_brace(g, m.end() - 1, g.len())?;
        let list = &g[m.end()..end];
        let mut at = 0;
        // The following line break belongs to the next entry.
        while let Some(e) = re!(r"\n[ \t]*=\d+\.\d+\.\d+\s").find_at(list, at) {
            at = e.end() - 1;
            edits.replace(m.end() + e.start(), m.end() + at, "");
            report.edited += 1;
        }
    }
    (report.edited > 0).then(|| edits.apply(g)).transpose()
}

/// Province sizes raised to a fresh game's; never lowered.
pub fn province_sizes(s: &State, reference: &State, report: &mut Report) -> Result<Option<State>> {
    let value = re!(r"\bprovince_size_value=([\d.]+)");
    let level = re!(r"\bprovince_size_level=(\d+)");
    let mut fresh = HashMap::new();
    for e in reference.records("provinces")? {
        let text = e.text(&reference.g);
        if let (Some(v), Some(l)) = (capture(value, text), capture(level, text)) {
            fresh.insert(e.key(&reference.g), (v, l));
        }
    }
    let g = &s.g[..];
    let mut edits = Edits::default();
    for e in s.records("provinces")? {
        let text = e.text(g);
        let Some((new_value, new_level)) = fresh.get(e.key(g)) else {
            continue;
        };
        let (Some(v), Some(l)) = (value.captures(text), level.captures(text)) else {
            continue;
        };
        let (v, l) = (v.get(1).unwrap(), l.get(1).unwrap());
        if number::<u32>(new_level) <= number(l.as_bytes()) {
            continue;
        }
        edits.replace(e.open + v.start(), e.open + v.end(), *new_value);
        edits.replace(e.open + l.start(), e.open + l.end(), *new_level);
        report.edited += 1;
    }
    (report.edited > 0).then(|| edits.apply(g)).transpose()
}

/// Innovations a fresh game lists for every culture. Written undiscovered, unless the fresh
/// game's culture of the same template starts with one and this culture has reached its era.
pub fn innovations(
    s: &State,
    reference: &State,
    eras: &HashMap<String, String>,
    report: &mut Report,
) -> Result<Option<State>> {
    let mut everywhere: Option<BTreeSet<&[u8]>> = None;
    let mut starts: HashMap<Option<&[u8]>, HashSet<&[u8]>> = HashMap::new();
    for culture in cultures(reference)? {
        if culture.list_end.is_some() {
            let listed = &culture.innovations;
            match &mut everywhere {
                Some(all) => all.retain(|i| listed.contains_key(i)),
                None => everywhere = Some(listed.keys().copied().collect()),
            }
        }
        starts.entry(culture.template).or_default().extend(
            culture
                .innovations
                .iter()
                .filter(|(_, done)| **done)
                .map(|(i, _)| *i),
        );
    }
    let everywhere = everywhere.unwrap_or_default();
    let mut edits = Edits::default();
    let mut discovered = 0;
    for culture in cultures(s)? {
        let Some(end) = culture.list_end else {
            continue;
        };
        let mut rows = String::new();
        for key in &everywhere {
            if culture.innovations.contains_key(key) {
                continue;
            }
            let key_text = string(key);
            let era = eras
                .get(&key_text)
                .and_then(|e| ERAS.iter().position(|k| k == e));
            let reached = era.is_some() && culture.era >= era;
            let started = starts
                .get(&culture.template)
                .is_some_and(|known| known.contains(key));
            rows.push_str(&format!(" {{\n\t\t\t\t\ttype={key_text}\n"));
            if reached && started {
                rows.push_str("\t\t\t\t\tprogress=100\n");
                discovered += 1;
            }
            rows.push_str("\t\t\t\t}\n");
        }
        if !rows.is_empty() {
            edits.insert(end, rows);
            report.edited += 1;
        }
    }
    if discovered > 0 {
        report.note(format!("{discovered} written as already discovered"));
    }
    (report.edited > 0).then(|| edits.apply(&s.g)).transpose()
}

/// History id and character id for every character from history.
fn character_lookup(s: &State) -> Result<HashMap<&[u8], &[u8]>> {
    let Some(b) = s.locate("character_lookup")? else {
        return Ok(HashMap::new());
    };
    Ok(re!(r"(?m)^[ \t]*([^\s={}]+)=(\d+)[ \t]*$")
        .captures_iter(&s.g[b.open + 1..b.close])
        .map(|m| (m.get(1).unwrap().as_bytes(), m.get(2).unwrap().as_bytes()))
        .collect())
}
/// Culture id and template, in file order.
fn templates(s: &State) -> Result<Vec<(&[u8], &[u8])>> {
    let g = &s.g[..];
    Ok(s.records("culture_manager/cultures")?
        .iter()
        .filter_map(|e| {
            let template = capture(re!(r#"culture_template="([^"]+)""#), e.text(g))?;
            Some((e.key(g), template))
        })
        .collect())
}
/// Maps a reference culture to this save's culture of the same template.
struct CultureMap<'a> {
    theirs: HashMap<&'a [u8], &'a [u8]>,
    ours: HashMap<&'a [u8], &'a [u8]>,
}
impl<'a> CultureMap<'a> {
    fn new(s: &'a State, reference: &'a State) -> Result<Self> {
        let mut ours = HashMap::new();
        for (id, template) in templates(s)? {
            ours.entry(template).or_insert(id);
        }
        Ok(Self {
            theirs: templates(reference)?.into_iter().collect(),
            ours,
        })
    }
    fn get(&self, culture: &[u8]) -> Option<&'a [u8]> {
        self.ours.get(self.theirs.get(culture)?).copied()
    }
}
/// People whose culture cannot be resolved, from the same person in the reference.
pub fn headless_cultures(
    s: &State,
    reference: &State,
    report: &mut Report,
) -> Result<Option<State>> {
    let g = &s.g[..];
    let ours = Cultures::new(s)?;
    let theirs = Cultures::new(reference)?;
    let map = CultureMap::new(s, reference)?;
    let history: HashMap<&[u8], &[u8]> = character_lookup(s)?
        .into_iter()
        .map(|(history, id)| (id, history))
        .collect();
    let lookup = character_lookup(reference)?;
    let people: HashMap<&[u8], _> = theirs.living.iter().copied().collect();
    let mut edits = Edits::default();
    for (id, person) in &ours.living {
        if ours.of(person).is_some() {
            continue;
        }
        let Some(history) = history.get(id) else {
            report.left("people", "not from the game's history");
            continue;
        };
        let Some(other) = lookup.get(history).and_then(|id| people.get(id)) else {
            report.left("people", "not in the reference");
            continue;
        };
        let Some(culture) = theirs.of(other) else {
            report.left("people", "no culture in the reference either");
            continue;
        };
        let Some(culture) = map.get(culture) else {
            report.left("people", "this save does not have their culture");
            continue;
        };
        let text = person.text(g);
        let Some(at) = memmem::find(text, b"\n\trite=")
            .or_else(|| memchr::memchr(b'\n', text.get(1..)?).map(|i| i + 1))
        else {
            continue;
        };
        edits.insert(person.open + at, [b"\n\tculture=", culture].concat());
        report.edited += 1;
    }
    (report.edited > 0).then(|| edits.apply(g)).transpose()
}
/// Counties left without a culture, from the same county in the reference.
pub fn county_cultures(s: &State, reference: &State, report: &mut Report) -> Result<Option<State>> {
    let g = &s.g[..];
    let pattern = re!(r"\n\t+culture=(\d+)");
    let map = CultureMap::new(s, reference)?;
    let fresh = reference.by_key("county_manager/counties")?;
    let mut edits = Edits::default();
    for e in s.records("county_manager/counties")? {
        let Some(m) = pattern
            .captures(e.text(g))
            .and_then(|m| m.get(1))
            .filter(|m| m.as_bytes() == NONE)
        else {
            continue;
        };
        let culture = fresh
            .get(e.key(g))
            .and_then(|c| capture(pattern, c.text(&reference.g)))
            .and_then(|c| map.get(c));
        match culture {
            Some(culture) => {
                edits.replace(e.open + m.start(), e.open + m.end(), culture);
                report.edited += 1;
            }
            None => report.left(&string(e.key(g)), "no matching culture"),
        }
    }
    (report.edited > 0).then(|| edits.apply(g)).transpose()
}

/// A pressed claim on each county the player's realm lost in the update, on both sides.
pub fn lost_land(
    s: &State,
    source: &State,
    map: &GameMap,
    report: &mut Report,
) -> Result<Option<State>> {
    let (before, after) = (Land::new(source)?, Land::new(s)?);
    let lost = land_lost(&before, &after);
    let Some(player) = after.player else {
        return Ok(None);
    };
    if lost.is_empty() {
        return Ok(None);
    }
    let g = &s.g[..];
    let mut wanted: BTreeMap<u32, &[u8]> = BTreeMap::new();
    for land in &lost {
        let county = map.barony_county.get(&land.title).unwrap_or(&land.title);
        match after.by_key.get(county.as_bytes()) {
            Some(id) => {
                wanted.extend(number::<u32>(id).map(|n| (n, *id)));
                report.note(format!(
                    "{}: held by {} before the update, now by {} outside your realm",
                    land.title, land.held_by, land.now_held_by
                ));
            }
            None => report.left(&land.title, "its county is not in this save"),
        }
    }
    let Some(person) = s.by_key("living")?.get(player).copied() else {
        report.left("claims", "the player is not among the living");
        return Ok(None);
    };
    let text = person.text(g);
    let list = re!(r"\n\t+claim=\{\s*((?:\{[^{}]*\}\s*)+)\}").captures(text);
    if let Some(m) = &list {
        let have: HashSet<u32> = re!(r"title=(\d+)")
            .captures_iter(&m[1])
            .filter_map(|m| number(&m[1]))
            .collect();
        let before = wanted.len();
        wanted.retain(|id, _| !have.contains(id));
        if wanted.len() < before {
            report.note(format!(
                "{} of these counties already claimed",
                before - wanted.len()
            ));
        }
    }
    if wanted.is_empty() {
        return Ok(None);
    }
    let claims: String = wanted
        .keys()
        .map(|t| format!("{{\n\t\t\t\ttitle={t}\n\t\t\t\tpressed=yes\n\t\t\t}}\n "))
        .collect();
    let mut edits = Edits::default();
    if let Some(m) = list {
        edits.insert(person.open + m.get(0).unwrap().end() - 1, claims);
    } else if let Some(m) = re!(r"\n\talive_data=\{").find(text) {
        edits.insert(person.open + m.end(), format!("\n\t\tclaim={{ {claims}}}"));
    } else {
        report.left("claims", "the player has no data to write them into");
        return Ok(None);
    }
    let titles = s.by_key("landed_titles/landed_titles")?;
    let player = string(player);
    for id in wanted.values() {
        let title = titles[id];
        match re!(r"\n\tclaim=\{([\d\s]*)\}").find(title.text(g)) {
            Some(m) => edits.insert(title.open + m.end() - 1, format!(" {player} ")),
            None => edits.insert(title.open + 1, format!("\n\tclaim={{ {player} }}")),
        }
        report.edited += 1;
    }
    edits.apply(g).map(Some)
}
