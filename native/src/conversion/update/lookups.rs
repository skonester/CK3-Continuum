//! What 1.21's scripts look up by name in a save that began before 1.21: cultures, faiths, rites,
//! and the links between baronies, counties and their barons. Not part of ck3-save-updater.
use super::super::Result;
use super::{
    Report,
    host::{read_script, rx, script_files, top_blocks},
    text::{Block, Edits, State, blocks, capture, field, field_value, re, string},
};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::Path,
};

fn ids(list: &[u8]) -> impl Iterator<Item = &[u8]> {
    list.split(u8::is_ascii_whitespace)
        .filter(|id| !id.is_empty() && id.iter().all(u8::is_ascii_digit))
}
fn list_of(s: &State, b: Block) -> &[u8] {
    &s.g[b.open + 1..b.close]
}

const CULTURES: &str = "culture_manager/cultures";
const TEMPLATES: &str = "culture_manager/template_cultures";
struct CultureRow<'a> {
    id: &'a [u8],
    block: Block,
    template: Option<&'a [u8]>,
    head: Option<&'a [u8]>,
    parents: Vec<&'a [u8]>,
}
fn culture_rows(s: &State) -> Result<Vec<CultureRow<'_>>> {
    let g = &s.g[..];
    Ok(s.records(CULTURES)?
        .into_iter()
        .map(|block| {
            let text = block.text(g);
            CultureRow {
                id: block.key(g),
                block,
                template: capture(re!(r#"\n\t\t\tculture_template="(\w+)""#), text),
                head: capture(re!(r"\thead_determination=(\w+)"), text),
                parents: capture(re!(r"\tparents=\{([^}]*)\}"), text)
                    .map(|list| ids(list).collect())
                    .unwrap_or_default(),
            }
        })
        .collect())
}
/// The game finds `culture:<key>` by its place in `template_cultures`, which follows the order of its
/// own culture files. A save without 1.21's new cultures therefore names the wrong culture from the
/// first new one on. Adds the new cultures and rewrites the list in the fresh game's order; also
/// names who heads each culture, which 1.21 leaves invalid.
pub fn cultures(s: &State, reference: &State, report: &mut Report) -> Result<Option<State>> {
    let g = &s.g[..];
    let (ours, theirs) = (culture_rows(s)?, culture_rows(reference)?);
    let mut edits = Edits::default();

    let fresh: HashMap<&[u8], &CultureRow> = theirs.iter().map(|c| (c.id, c)).collect();
    let heads: HashMap<&[u8], &[u8]> = theirs
        .iter()
        .filter_map(|c| Some((c.template?, c.head?)))
        .collect();
    let by_id: HashMap<&[u8], &CultureRow> = ours.iter().map(|c| (c.id, c)).collect();
    let mut named = 0;
    for culture in &ours {
        let Some(m) = re!(r#"\t(invalid="")"#)
            .captures(culture.block.text(g))
            .and_then(|m| m.get(1))
        else {
            continue;
        };
        let head = std::iter::once(culture)
            .chain(culture.parents.iter().filter_map(|p| by_id.get(p).copied()))
            .find_map(|c| c.head.or_else(|| heads.get(c.template?).copied()))
            .unwrap_or(b"head_determination_domain");
        let at = culture.block.open;
        edits.replace(
            at + m.start(),
            at + m.end(),
            [b"head_determination=", head].concat(),
        );
        named += 1;
    }
    if named > 0 {
        report.edited += named;
        report.note(format!("{named} cultures told how their head is chosen"));
    }

    if let (Some(list), Some(order)) = (s.locate(TEMPLATES)?, reference.locate(TEMPLATES)?) {
        let order: Vec<_> = ids(list_of(reference, order))
            .filter_map(|id| fresh.get(id).copied())
            .filter(|c| c.template.is_some())
            .collect();
        let known: HashSet<_> = order.iter().filter_map(|c| c.template).collect();
        let foreign = ids(list_of(s, list))
            .filter_map(|id| by_id.get(id)?.template)
            .filter(|t| !known.contains(t))
            .count();
        if foreign > 0 {
            report.left_many(
                "cultures",
                "from a mod, so the game's order is unknown",
                foreign as u32,
            );
        } else {
            let mut id_of: HashMap<&[u8], Vec<u8>> = HashMap::new();
            for culture in &ours {
                if let Some(template) = culture.template {
                    id_of.entry(template).or_insert_with(|| culture.id.to_vec());
                }
            }
            let mut next = s.next_index(CULTURES)?;
            let mut new = Vec::new();
            for culture in &order {
                let template = culture.template.unwrap_or_default();
                if !id_of.contains_key(template) {
                    id_of.insert(template, next.to_string().into_bytes());
                    new.push(*culture);
                    next += 1;
                }
            }
            let end = ours.last().map(|c| c.block.close + 1);
            let end = match (end, s.locate(CULTURES)?) {
                (Some(end), _) => end,
                (None, Some(b)) => b.open + 1,
                (None, None) => return Ok(None),
            };
            let mut rows = Vec::new();
            for culture in &new {
                let template = culture.template.unwrap_or_default();
                rows.extend_from_slice(b"\n\t\t");
                rows.extend_from_slice(&id_of[template]);
                rows.push(b'=');
                rows.extend(new_culture(reference, culture, |id| {
                    id_of.get(fresh.get(id)?.template?).cloned()
                })?);
            }
            if !new.is_empty() {
                edits.insert(end, rows);
                report.edited += new.len() as u32;
                let names: Vec<_> = new
                    .iter()
                    .map(|c| string(c.template.unwrap_or_default()))
                    .collect();
                report.note(format!("New cultures: {}", names.join(", ")));
            }
            let wanted: Vec<_> = order
                .iter()
                .map(|c| &id_of[c.template.unwrap_or_default()][..])
                .collect();
            let have: Vec<_> = ids(list_of(s, list)).collect();
            if wanted != have {
                let wrong = wanted
                    .iter()
                    .enumerate()
                    .filter(|(i, id)| have.get(*i) != Some(id))
                    .count();
                edits.replace(
                    list.open + 1,
                    list.close,
                    [b" ", &wanted.join(&b' ')[..], b" "].concat(),
                );
                report.edited += 1;
                report.note(format!(
                    "{wrong} cultures were in another culture's place in the game's list"
                ));
            }
        }
    }
    (report.edited > 0).then(|| edits.apply(g)).transpose()
}
/// A fresh game's culture without its people, its neighbours and what happened to it.
fn new_culture(
    reference: &State,
    culture: &CultureRow,
    id_of: impl Fn(&[u8]) -> Option<Vec<u8>>,
) -> Result<Vec<u8>> {
    let g = &reference.g[..];
    let (open, close) = (culture.block.open, culture.block.close);
    let mut cuts: Vec<(usize, usize)> = blocks(g, open + 1, close)?
        .iter()
        .filter(|b| [&b"acceptance"[..], b"acceptance_changes", b"variables"].contains(&b.key(g)))
        .map(|b| (b.open - 1 - b.key(g).len(), b.close + 1))
        .collect();
    cuts.extend(
        re!(r"\n\t\t\t(?:head|culture_marker|spread_marker)=[^\n]*")
            .find_iter(&g[open..close])
            .map(|m| (open + m.start(), open + m.end())),
    );
    cuts.sort_unstable();
    let mut text = Vec::new();
    let mut at = open;
    for (start, end) in cuts {
        // The line's own indent goes with it.
        let start = g[at..start]
            .iter()
            .rposition(|b| !b.is_ascii_whitespace())
            .map_or(at, |i| at + i + 1);
        text.extend_from_slice(&g[at..start]);
        at = end;
    }
    text.extend_from_slice(&g[at..=close]);
    let parents: Vec<_> = culture.parents.iter().filter_map(|p| id_of(p)).collect();
    let list = if parents.is_empty() {
        Vec::new()
    } else {
        [b"\tparents={ ", &parents.join(&b' ')[..], b" }"].concat()
    };
    Ok(re!(r"\tparents=\{[^}]*\}")
        .replace(&text, regex::bytes::NoExpand(&list))
        .into_owned())
}

/// Faiths and rites that lost their own key when 1.20 regrouped them, and where they went.
const REGROUPED: [(&str, &str); 6] = [
    ("coptic", "coptic_rite"),
    ("ashari", "shafii"),
    ("maturidi", "hanafi"),
    ("mutazila", "hanafi"),
    ("muwalladi", "maliki"),
    ("hafizi", "ismaili"),
];
fn definitions(folder: &Path) -> Result<Vec<(String, Option<String>)>> {
    let mut out = Vec::new();
    for file in script_files(folder, false) {
        for (key, body) in top_blocks(&read_script(&file)?) {
            let faith = rx!(r"(?m)^\s*faith\s*=\s*(\w+)").captures(body);
            out.push((key.to_owned(), faith.map(|m| m[1].to_owned())));
        }
    }
    Ok(out)
}
struct Creed {
    block: Block,
    kind: String,
    tag: (usize, usize),
    name: String,
    people: usize,
}
fn creeds(
    s: &State,
    path: &str,
    kind: &regex::bytes::Regex,
    people: &HashMap<&[u8], usize>,
) -> Result<Vec<Creed>> {
    let g = &s.g[..];
    Ok(s.records(path)?
        .into_iter()
        .filter_map(|block| {
            let text = block.text(g);
            let tag = re!(r#"\n\t+tag="([^"]*)""#).captures(text)?.get(1)?;
            Some(Creed {
                block,
                kind: capture(kind, text).map(string).unwrap_or_default(),
                tag: (block.open + tag.start(), block.open + tag.end()),
                name: string(tag.as_bytes()),
                people: people.get(block.key(g)).copied().unwrap_or(0),
            })
        })
        .collect())
}
/// Of each group, the member with the most followers; the older one when they are equal.
fn largest<'c>(groups: impl Iterator<Item = (String, &'c Creed)>) -> BTreeMap<String, &'c Creed> {
    let mut out: BTreeMap<String, &Creed> = BTreeMap::new();
    for (key, creed) in groups {
        out.entry(key)
            .and_modify(|best| {
                if creed.people > best.people {
                    *best = creed;
                }
            })
            .or_insert(creed);
    }
    out
}
/// A faith from before 1.20 has no type, and the game finds `faith:<key>` and `rite:<key>` by tag, so
/// scripts about Sunni, Theravada or Chalcedonian faiths find nothing. Every faith gets the type its
/// rite belongs to; the largest of each type also gets its key. No faith or follower is moved.
pub fn faiths(s: &State, game: &Path, report: &mut Report) -> Result<Option<State>> {
    let g = &s.g[..];
    let faith_types: HashSet<String> = definitions(&game.join("common/religion/faith_types"))?
        .into_iter()
        .map(|d| d.0)
        .collect();
    let rite_types: HashMap<String, Option<String>> =
        definitions(&game.join("common/religion/rite_types"))?
            .into_iter()
            .collect();
    let mut followers: HashMap<&[u8], usize> = HashMap::new();
    for m in re!(r"\n\t+rite=(\d+)\s").captures_iter(g) {
        *followers.entry(m.get(1).unwrap().as_bytes()).or_default() += 1;
    }
    let rites = creeds(
        s,
        "rites/database",
        re!(r#"\brite_type="?(\w+)"#),
        &followers,
    )?;
    let mut believers: HashMap<&[u8], usize> = HashMap::new();
    for rite in &rites {
        if let Some(faith) = capture(re!(r"[\n\t]faith=(\d+)"), rite.block.text(g)) {
            *believers.entry(faith).or_default() += rite.people;
        }
    }
    let faiths = creeds(
        s,
        "faiths/database",
        re!(r#"\bfaith_type="?(\w+)"#),
        &believers,
    )?;
    let regrouped = |name: &str| {
        REGROUPED
            .iter()
            .find(|r| r.0 == name)
            .map_or(name, |r| r.1)
            .to_owned()
    };
    let mut edits = Edits::default();

    let mut tags: HashSet<String> = faiths.iter().map(|f| f.name.clone()).collect();
    let mut typed = Vec::new();
    for faith in faiths.iter().filter(|f| f.kind.is_empty()) {
        let kind = if faith_types.contains(&faith.name) {
            Some(faith.name.clone())
        } else {
            rite_types.get(&regrouped(&faith.name)).cloned().flatten()
        };
        let place = re!(r#"\bfaith_type=("")"#)
            .captures(faith.block.text(g))
            .and_then(|m| m.get(1));
        match (kind.filter(|k| faith_types.contains(k)), place) {
            (Some(kind), Some(m)) => {
                let at = faith.block.open;
                edits.replace(at + m.start(), at + m.end(), kind.clone());
                report.edited += 1;
                typed.push((kind, faith));
            }
            _ => report.left("faiths", "1.21 has no faith for them"),
        }
    }
    for (kind, faith) in largest(typed.into_iter()) {
        if tags.insert(kind.clone()) {
            report.note(format!("{} is now {kind}", faith.name));
            edits.replace(faith.tag.0, faith.tag.1, kind);
        }
    }

    let mut tags: HashSet<String> = rites.iter().map(|r| r.name.clone()).collect();
    let kinds: HashSet<String> = rites.iter().map(|r| r.kind.clone()).collect();
    let named = largest(
        rites
            .iter()
            .filter(|r| !r.kind.is_empty())
            .map(|r| (r.kind.clone(), r)),
    );
    let untyped = largest(
        rites
            .iter()
            .filter(|r| r.kind.is_empty())
            .map(|r| (regrouped(&r.name), r))
            .filter(|(kind, _)| rite_types.contains_key(kind) && !kinds.contains(kind)),
    );
    for (kind, rite) in &untyped {
        let Some(m) = re!(r"[\n\t]faith=\d").find(rite.block.text(g)) else {
            continue;
        };
        edits.insert(
            rite.block.open + m.start() + 1,
            format!("rite_type={kind}\t\t\t"),
        );
        report.edited += 1;
    }
    for (kind, rite) in named.into_iter().chain(untyped) {
        if rite_types.contains_key(&kind) && tags.insert(kind.clone()) {
            report.note(format!("The rite {} is now {kind}", rite.name));
            edits.replace(rite.tag.0, rite.tag.1, kind);
            report.edited += 1;
        }
    }
    (report.edited > 0).then(|| edits.apply(g)).transpose()
}

/// A barony its county does not list, or that answers to no county; and a baron who still answers to
/// someone left with only a barony, rather than to the holder of the county.
pub fn baronies(s: &State, report: &mut Report) -> Result<Option<State>> {
    const TITLES: &str = "landed_titles/landed_titles";
    let g = &s.g[..];
    let titles = s.by_key(TITLES)?;
    let key_of = |b: &Block| {
        capture(
            re!(r#"\bkey="?([\w\-']+)"#),
            &g[b.open..b.close.min(b.open + 400)],
        )
        .unwrap_or_default()
    };
    let mut edits = Edits::default();
    let mut missing: BTreeMap<usize, (Block, Vec<&[u8]>)> = BTreeMap::new();
    let mut counties: HashMap<&[u8], &[u8]> = HashMap::new();
    let mut above_baron: HashSet<&[u8]> = HashSet::new();
    let list = re!(r"\n\tde_jure_vassals=\{([^}]*)\}");
    for barony in s.records(TITLES)? {
        let text = barony.text(g);
        let holder = field_value(text, "holder");
        if !key_of(&barony).starts_with(b"b_") {
            above_baron.extend(holder);
            continue;
        }
        let Some((liege, county)) = field_value(text, "de_jure_liege")
            .and_then(|id| Some((id, *titles.get(id)?)))
            .filter(|(_, county)| key_of(county).starts_with(b"c_"))
        else {
            continue;
        };
        if let (Some(holder), Some(count)) = (holder, field_value(county.text(g), "holder")) {
            counties.insert(holder, count);
            if field(text, "de_facto_liege").is_none()
                && let Some(m) = re!(r"\bkey=\S+").find(text)
            {
                edits.insert(
                    barony.open + m.end(),
                    [b"\n\tde_facto_liege=", liege].concat(),
                );
                report.edited += 1;
            }
        }
        let listed = capture(list, county.text(g)).unwrap_or_default();
        if !ids(listed).any(|id| id == barony.key(g)) {
            missing
                .entry(county.open)
                .or_insert_with(|| (county, Vec::new()))
                .1
                .push(barony.key(g));
        }
    }
    for (county, baronies) in missing.values() {
        let text = county.text(g);
        report.edited += baronies.len() as u32;
        report.note(format!(
            "{} lists its baronies again",
            string(key_of(county))
        ));
        match list.captures(text).and_then(|m| m.get(1)) {
            Some(m) => {
                let all: Vec<_> = ids(m.as_bytes()).chain(baronies.iter().copied()).collect();
                let at = county.open;
                edits.replace(
                    at + m.start(),
                    at + m.end(),
                    [b" ", &all.join(&b' ')[..], b" "].concat(),
                );
            }
            None => {
                let Some((_, end)) = field(text, "de_jure_liege") else {
                    continue;
                };
                edits.insert(
                    county.open + end,
                    [b"\n\tde_jure_vassals={ ", &baronies.join(&b' ')[..], b" }"].concat(),
                );
            }
        }
    }
    for section in ["vassal_contracts/active", "vassal_contracts/database"] {
        for contract in s.records(section)? {
            let text = contract.text(g);
            let Some(vassal) = capture(re!(r"[\n\t ]vassal=(\d+)"), text) else {
                continue;
            };
            let Some(liege) = re!(r"[\n\t ]liege=(\d+)")
                .captures(text)
                .and_then(|m| m.get(1))
            else {
                continue;
            };
            let Some(count) = counties.get(vassal) else {
                continue;
            };
            // Only between two barons, where one cannot be the other's liege.
            if above_baron.contains(vassal)
                || above_baron.contains(liege.as_bytes())
                || !counties.contains_key(liege.as_bytes())
                || count == &vassal
            {
                continue;
            }
            let at = contract.open;
            edits.replace(at + liege.start(), at + liege.end(), *count);
            report.edited += 1;
            report.note("A baron answers to his county's holder again".into());
        }
    }
    (report.edited > 0).then(|| edits.apply(g)).transpose()
}

/// What 1.21 no longer knows and wrote back as nothing: modifiers and game rules, most from mods.
pub fn blanks(s: &State, report: &mut Report) -> Result<Option<State>> {
    let g = &s.g[..];
    let mut edits = Edits::default();
    let empty = re!(
        r#"\n\t+(?:timed_)?modifier=\{\n\t+modifier=""[^"{}]*(?:"(?:[^"\\]|\\[\x00-\xff])*"[^"{}]*)*\}\n?"#
    );
    for m in empty.find_iter(g) {
        edits.replace(m.start(), m.end(), "\n");
        report.edited += 1;
    }
    for m in re!(r#"[\n\t](?:modifiers|settings?)=\{([^{}]*)\}"#).captures_iter(g) {
        let list = m.get(1).unwrap();
        for e in re!(r#" """#).find_iter(list.as_bytes()) {
            edits.replace(list.start() + e.start(), list.start() + e.end(), "");
            report.edited += 1;
        }
    }
    (report.edited > 0).then(|| edits.apply(g)).transpose()
}
