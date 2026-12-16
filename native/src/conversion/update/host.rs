//! What CK3 1.21 allows where, read from the installed game's own files.
//! Ported from ck3-save-updater's host_rules.py, copyright (c) 2026 Dustin Darcy.
use super::super::{Result, fail};
use regex::Regex;
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

macro_rules! rx {
    ($pattern:literal) => {{
        static PATTERN: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| regex::Regex::new($pattern).unwrap());
        &*PATTERN
    }};
}
pub(super) use rx;

pub type Names = Arc<HashSet<String>>;

/// `.txt` files under a folder, in the order the game reads them.
pub fn script_files(folder: &Path, recursive: bool) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut folders = vec![folder.to_path_buf()];
    while let Some(next) = folders.pop() {
        for entry in fs::read_dir(next).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                if recursive {
                    folders.push(path);
                }
            } else if path.extension().is_some_and(|e| e == "txt") {
                out.push(path);
            }
        }
    }
    out.sort_by_cached_key(|p| {
        p.iter()
            .map(|part| part.to_string_lossy().to_lowercase())
            .collect::<Vec<_>>()
    });
    out
}
pub fn read_text(path: &Path) -> Result<String> {
    let bytes = fs::read(path).map_err(|e| fail(format!("{}: {e}", path.display())))?;
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
    Ok(String::from_utf8_lossy(bytes).replace("\r\n", "\n"))
}
/// A script file without its comments.
pub fn read_script(path: &Path) -> Result<String> {
    Ok(rx!(r"#[^\n]*")
        .replace_all(&read_text(path)?, "")
        .into_owned())
}
/// (key, text) for every block that starts at column 0.
pub fn top_blocks(text: &str) -> Vec<(&str, &str)> {
    let heads: Vec<_> = rx!(r#"(?m)^([^\s={}#"]+)\s*=\s*\{"#)
        .captures_iter(text)
        .map(|m| (m.get(0).unwrap().start(), m.get(1).unwrap().as_str()))
        .collect();
    heads
        .iter()
        .enumerate()
        .map(|(i, (start, key))| {
            let end = heads.get(i + 1).map_or(text.len(), |h| h.0);
            (*key, &text[*start..end])
        })
        .collect()
}
pub fn words(text: &str) -> impl Iterator<Item = &str> {
    rx!(r#"[^\s={}#"]+"#).find_iter(text).map(|m| m.as_str())
}
fn first<'a>(pattern: &Regex, text: &'a str) -> Option<&'a str> {
    Some(pattern.captures(text)?.get(1)?.as_str())
}
fn list(pattern: &Regex, text: &str) -> Vec<String> {
    first(pattern, text).map_or_else(Vec::new, |l| words(l).map(Into::into).collect())
}
/// The text inside `key = { ... }` with its whitespace collapsed; None when absent or empty.
fn inner(pattern: &Regex, text: &str) -> Option<String> {
    let start = pattern.find(text)?.end();
    let mut depth = 1;
    let mut end = text.len();
    for (i, b) in text[start..].bytes().enumerate() {
        match b {
            b'{' => depth += 1,
            b'}' => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            end = start + i;
            break;
        }
    }
    let collapsed = text[start..end]
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    (!collapsed.is_empty()).then_some(collapsed)
}
/// `castle_03` -> `castle`; a key without a numbered tier is its own family.
pub fn family(key: &str) -> &str {
    match key.rsplit_once('_') {
        Some((head, tail)) if !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit()) => head,
        _ => key,
    }
}
/// The number a key ends in, or 1.
pub fn level(key: &str) -> u32 {
    key.rsplit('_')
        .next()
        .and_then(|t| t.parse().ok())
        .unwrap_or(1)
}

pub struct Verdict {
    /// None when the answer depends on something the save and game files cannot tell.
    pub ok: Option<bool>,
    pub why: String,
}
impl Verdict {
    fn new(ok: Option<bool>, why: String) -> Self {
        Self { ok, why }
    }
    pub fn legal(&self) -> bool {
        self.ok == Some(true)
    }
}
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Holding,
    Resource,
    Regular,
    DuchyCapital,
    Special,
}
pub struct District {
    pub buildings: HashSet<String>,
    pub file: String,
    pub kind: Kind,
    pub primary: Option<String>,
    gated: bool,
    enabled: Option<String>,
    potential: Option<String>,
}
#[derive(Clone, Default)]
pub enum Parameters {
    #[default]
    Unknown,
    Known(Names),
    /// Asks whether the culture is the only obstacle.
    Every,
}
impl Parameters {
    fn has(&self, key: &str) -> Option<bool> {
        match self {
            Self::Unknown => None,
            Self::Known(set) => Some(set.contains(key)),
            Self::Every => Some(true),
        }
    }
}
/// What a condition may ask about a province. None means the save does not say.
#[derive(Clone, Default)]
pub struct Place {
    pub county_capital: bool,
    pub holding: String,
    pub county_goods: Option<Names>,
    pub government_flags: Option<Names>,
    pub main_building: Option<String>,
    pub buildings: Option<Names>,
    pub innovations: Option<Names>,
    pub duchy_capital: Option<bool>,
    pub coastal: Option<bool>,
    pub riverside: Option<bool>,
    pub culture: Parameters,
    pub holder_culture: Parameters,
    pub terrain: Option<String>,
    pub top_capital_county: Option<bool>,
    pub realm_border: Option<bool>,
}
impl Place {
    pub fn with_every_parameter(&self) -> Self {
        Self {
            culture: Parameters::Every,
            holder_culture: Parameters::Every,
            ..self.clone()
        }
    }
}

#[derive(Default)]
pub struct HostRules {
    pub districts: HashMap<String, District>,
    pub level_required: HashMap<String, u32>,
    buildings: HashSet<String>,
    slots: HashMap<String, usize>,
    enabled: HashMap<String, String>,
    /// The building's own construction conditions, in the order they are checked.
    conditions: [(&'static str, HashMap<String, String>); 3],
    triggers: HashMap<String, String>,
    next: HashMap<String, String>,
    parameters: HashMap<String, Vec<String>>,
    chains: HashMap<String, Vec<String>>,
}
impl HostRules {
    pub fn load(game: &Path) -> Result<Self> {
        let common = game.join("common");
        let mut rules = Self::default();
        rules.conditions[0].0 = "can_construct_potential";
        rules.conditions[1].0 = "can_construct_showing_failures_only";
        rules.conditions[2].0 = "can_construct";
        let potential = rx!(r"(?m)^\s*can_construct_potential\s*=\s*\{");
        let enabled = rx!(r"(?m)^\s*is_enabled\s*=\s*\{");
        let conditions = [
            potential,
            rx!(r"(?m)^\s*can_construct_showing_failures_only\s*=\s*\{"),
            rx!(r"(?m)^\s*can_construct\s*=\s*\{"),
        ];
        for file in script_files(&common.join("buildings"), true) {
            for (key, body) in top_blocks(&read_script(&file)?) {
                if rules.buildings.insert(key.into())
                    && let Some((head, tail)) = key.rsplit_once('_')
                    && !head.is_empty()
                    && !tail.is_empty()
                    && tail.bytes().all(|b| b.is_ascii_digit())
                {
                    rules
                        .chains
                        .entry(head.into())
                        .or_default()
                        .push(key.into());
                }
                if let Some(next) = first(rx!(r#"\bnext_building\s*=\s*([^\s={}#"]+)"#), body) {
                    rules.next.insert(key.into(), next.into());
                }
                if let Some(n) = first(rx!(r"\bdistrict_level_requirement\s*=\s*(\d+)"), body) {
                    rules
                        .level_required
                        .insert(key.into(), n.parse().map_err(fail)?);
                }
                if let Some(n) =
                    first(rx!(r"\bbuilding_slots_for_host_district\s*=\s*(\d+)"), body)
                {
                    rules.slots.insert(key.into(), n.parse().map_err(fail)?);
                }
                if let Some(text) = inner(enabled, body) {
                    rules.enabled.insert(key.into(), text);
                }
                for (slot, pattern) in rules.conditions.iter_mut().zip(conditions) {
                    if let Some(text) = inner(pattern, body) {
                        slot.1.insert(key.into(), text);
                    }
                }
            }
        }
        for chain in rules.chains.values_mut() {
            chain.sort_by_key(|k| level(k));
        }
        for file in script_files(&common.join("scripted_triggers"), true) {
            for (key, body) in top_blocks(&read_script(&file)?) {
                let text = match (body.find('{'), body.rfind('}')) {
                    (Some(a), Some(b)) if a < b => body[a + 1..b]
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" "),
                    _ => String::new(),
                };
                rules.triggers.insert(key.into(), text);
            }
        }
        let primary = rx!(r#"\bprimary_building\s*=\s*([^\s={}#"]+)"#);
        for path in script_files(&common.join("districts"), true) {
            let file = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let kind = match &file {
                f if f.starts_with("holding") => Kind::Holding,
                f if f.starts_with("resource") => Kind::Resource,
                f if f.starts_with("regular") => Kind::Regular,
                f if f.starts_with("duchy_capital") => Kind::DuchyCapital,
                _ => Kind::Special,
            };
            for (key, body) in top_blocks(&read_script(&path)?) {
                // A district lists first tiers; each brings the tiers after it.
                let mut todo = list(rx!(r"\bbuildings\s*=\s*\{([^{}]*)\}"), body);
                todo.extend(
                    primary
                        .captures_iter(body)
                        .map(|m| m.get(1).unwrap().as_str().to_owned()),
                );
                let mut buildings = HashSet::new();
                while let Some(b) = todo.pop() {
                    if !buildings.contains(&b) {
                        todo.extend(rules.next.get(&b).cloned());
                        buildings.insert(b);
                    }
                }
                rules.districts.insert(
                    key.into(),
                    District {
                        buildings,
                        file: file.clone(),
                        kind,
                        primary: first(primary, body).map(Into::into),
                        gated: body.contains("can_construct_potential"),
                        enabled: inner(enabled, body),
                        potential: inner(potential, body),
                    },
                );
            }
        }
        if rules.districts.is_empty() || rules.buildings.is_empty() {
            return Err(fail("the CK3 folder has no 1.21 district files"));
        }
        for folder in ["traditions", "pillars", "innovations"] {
            for file in script_files(&common.join("culture").join(folder), true) {
                for (key, body) in top_blocks(&read_script(&file)?) {
                    if let Some(text) = inner(rx!(r"(?m)^\s*parameters\s*=\s*\{"), body) {
                        let given = rx!(r#"([^\s={}#"]+)\s*=\s*yes"#)
                            .captures_iter(&text)
                            .map(|m| m.get(1).unwrap().as_str().to_owned());
                        rules.parameters.insert(key.into(), given.collect());
                    }
                }
            }
        }
        Ok(rules)
    }
    pub fn parameters_of<'a>(&self, keys: impl Iterator<Item = &'a str>) -> Names {
        Arc::new(
            keys.filter_map(|k| self.parameters.get(k))
                .flatten()
                .cloned()
                .collect(),
        )
    }
    /// Regular district slots for a province size level, as the game computes them.
    pub fn regular_slots(size_level: u32) -> usize {
        (size_level as usize).div_ceil(2) + 1
    }
    /// Extra buildings a district with this primary building holds.
    pub fn building_slots(&self, primary: &str) -> usize {
        self.slots.get(primary).copied().unwrap_or(0)
    }
    /// A family's buildings in tier order.
    pub fn chain(&self, family: &str) -> &[String] {
        self.chains.get(family).map_or(&[], Vec::as_slice)
    }
    fn condition(&self, text: &str, place: &Place) -> Option<bool> {
        self.evaluate(&parse(text), place, 0, Scope::Province)
    }
    pub fn district_enabled(&self, district: &str, place: &Place) -> Verdict {
        match self.districts.get(district) {
            None => Verdict::new(
                Some(false),
                format!("{district} is not a district this game defines"),
            ),
            Some(d) => Verdict::new(
                d.enabled
                    .as_ref()
                    .map_or(Some(true), |text| self.condition(text, place)),
                format!("{district} is not enabled here"),
            ),
        }
    }
    /// Whether the building belongs to the district's line.
    pub fn building_in(&self, building: &str, district: &str) -> Verdict {
        if !self.buildings.contains(building) {
            return Verdict::new(
                Some(false),
                format!("{building} is not a building this game defines"),
            );
        }
        match self.districts.get(district) {
            None => Verdict::new(
                Some(false),
                format!("{district} is not a district this game defines"),
            ),
            Some(d) if !d.buildings.contains(building) => Verdict::new(
                Some(false),
                format!("{district} does not list {building}"),
            ),
            Some(d) => Verdict::new(
                (!d.gated).then_some(true),
                format!("{district} depends on a condition this reader does not evaluate"),
            ),
        }
    }
    /// Whether the building may stand in this district, with this primary, at this place.
    pub fn building_legal(
        &self,
        building: &str,
        district: &str,
        primary: &str,
        place: &Place,
    ) -> Verdict {
        let listed = self.building_in(building, district);
        if listed.ok == Some(false) {
            return listed;
        }
        let needed = self.level_required.get(building).copied().unwrap_or(1);
        if needed > level(primary) {
            return Verdict::new(
                Some(false),
                format!(
                    "{building} needs district level {needed}; {primary} gives {}",
                    level(primary)
                ),
            );
        }
        let own = std::iter::once(("is_enabled", &self.enabled))
            .chain(self.conditions.iter().map(|(label, table)| (*label, table)));
        for (label, table) in own {
            let Some(text) = table.get(building) else {
                continue;
            };
            match self.condition(text, place) {
                Some(true) => {}
                Some(false) => {
                    return Verdict::new(Some(false), format!("{building}'s {label} fails here"));
                }
                None => {
                    return Verdict::new(None, format!("{building}'s {label} cannot be checked"));
                }
            }
        }
        if listed.ok.is_none() {
            let potential = self.districts[district]
                .potential
                .as_ref()
                .and_then(|text| self.condition(text, place));
            if potential != Some(true) {
                return Verdict::new(
                    potential,
                    format!("{district}'s can_construct_potential does not hold here"),
                );
            }
        }
        Verdict::new(Some(true), String::new())
    }
    /// Refused here only because the culture lacks a parameter.
    pub fn only_culture_refuses(
        &self,
        building: &str,
        district: &str,
        primary: &str,
        place: &Place,
    ) -> bool {
        self.building_legal(
            building,
            district,
            primary,
            &place.with_every_parameter(),
        )
        .legal()
    }
    /// The district named for a wonder, or for another tier of its family.
    pub fn wonder_district(&self, building: &str) -> Option<&str> {
        if let Some((key, _)) = self.districts.get_key_value(&format!("{building}_district")) {
            return Some(key);
        }
        let prefix = format!("{}_", family(building));
        self.districts
            .keys()
            .filter(|d| {
                d.strip_prefix(&prefix)
                    .and_then(|d| d.strip_suffix("_district"))
                    .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
            })
            .min()
            .map(String::as_str)
    }
    fn or_higher(&self, place: &Place, key: &str) -> bool {
        let mut at = Some(key);
        let mut seen = HashSet::new();
        while let Some(b) = at {
            if !seen.insert(b) {
                return false;
            }
            if place.main_building.as_deref() == Some(b)
                || place.buildings.as_ref().is_some_and(|s| s.contains(b))
            {
                return true;
            }
            at = self.next.get(b).map(String::as_str);
        }
        false
    }
    fn evaluate(
        &self,
        items: &[(String, Value)],
        place: &Place,
        depth: u8,
        scope: Scope,
    ) -> Option<bool> {
        let each = |list: &[(String, Value)]| -> Vec<Option<bool>> {
            list.iter()
                .map(|it| self.evaluate(std::slice::from_ref(it), place, depth, scope))
                .collect()
        };
        let mut out = Vec::new();
        // Whether the current trigger_if / else_if / else chain is still looking for a branch.
        let mut open = false;
        for (key, value) in items {
            if let Value::List(body) = value
                && matches!(
                    key.as_str(),
                    "trigger_if" | "trigger_else_if" | "trigger_else"
                )
            {
                open |= key == "trigger_if";
                if !open {
                    continue;
                }
                if key == "trigger_else" {
                    out.push(self.evaluate(body, place, depth, scope));
                    open = false;
                    continue;
                }
                let limit = body.iter().find_map(|(k, v)| match v {
                    Value::List(l) if k == "limit" => Some(l),
                    _ => None,
                });
                match limit.map_or(Some(true), |l| self.evaluate(l, place, depth, scope)) {
                    None => {
                        out.push(None);
                        open = false;
                    }
                    Some(true) => {
                        let rest: Vec<_> =
                            body.iter().filter(|(k, _)| k != "limit").cloned().collect();
                        out.push(self.evaluate(&rest, place, depth, scope));
                        open = false;
                    }
                    Some(false) => {}
                }
                continue;
            }
            open = false;
            let yes = matches!(value, Value::Word(w) if w == "yes");
            let yes_no = yes || matches!(value, Value::Word(w) if w == "no");
            out.push(match (key.as_str(), value) {
                ("always", _) if yes_no => Some(yes),
                ("text", Value::Word(_)) => continue,
                ("AND" | "custom_tooltip", Value::List(l)) => self.evaluate(l, place, depth, scope),
                ("OR", Value::List(l)) => any(&each(l)),
                ("NOR", Value::List(l)) => any(&each(l)).map(|v| !v),
                ("NOT", Value::List(l)) => self.evaluate(l, place, depth, scope).map(|v| !v),
                ("has_potential_for_trade_good", Value::Word(w)) if scope == Scope::County => {
                    let good = w.rsplit(':').next().unwrap_or(w);
                    let good = good.strip_prefix("trade_good_").unwrap_or(good);
                    place.county_goods.as_ref().map(|s| s.contains(good))
                }
                ("has_innovation", Value::Word(w)) if scope == Scope::Culture => {
                    place.innovations.as_ref().map(|s| s.contains(w))
                }
                ("has_cultural_parameter", Value::Word(w)) if scope == Scope::Culture => {
                    place.culture.has(w)
                }
                ("has_cultural_parameter", Value::Word(w)) if scope == Scope::HolderCulture => {
                    place.holder_culture.has(w)
                }
                ("culture", Value::List(l)) if scope == Scope::Holder => {
                    self.evaluate(l, place, depth, Scope::HolderCulture)
                }
                ("this", Value::Not(w))
                    if scope == Scope::County && w.ends_with("top_liege.capital_county") =>
                {
                    place.top_capital_county.map(|v| !v)
                }
                ("any_neighboring_county", Value::List(l))
                    if scope == Scope::County
                        && l.iter().any(|(k, v)| {
                            matches!(v, Value::Not(w) if k.contains("top_liege") || w.contains("top_liege"))
                        }) =>
                {
                    place.realm_border
                }
                ("government_has_flag", Value::Word(w))
                    if matches!(scope, Scope::Holder | Scope::Province) =>
                {
                    place.government_flags.as_ref().map(|s| s.contains(w))
                }
                ("can_have_duchy_capital_building_trigger", _) if yes_no => {
                    place.duchy_capital.map(|v| v == yes)
                }
                (name, value)
                    if depth < 4
                        && (yes_no || matches!(value, Value::List(_)))
                        && self.triggers.contains_key(name) =>
                {
                    let mut body = self.triggers[name].clone();
                    if let Value::List(parameters) = value {
                        for (p, v) in parameters {
                            if let Value::Word(v) = v {
                                body = body.replace(&format!("${p}$"), v);
                            }
                        }
                    }
                    let result = self.evaluate(&parse(&body), place, depth + 1, scope);
                    if yes_no && !yes {
                        result.map(|v| !v)
                    } else {
                        result
                    }
                }
                _ if scope != Scope::Province => None,
                ("county", Value::List(l)) => self.evaluate(l, place, depth, Scope::County),
                ("culture", Value::List(l)) => self.evaluate(l, place, depth, Scope::Culture),
                ("scope:holder" | "holder" | "county.holder", Value::List(l)) => {
                    self.evaluate(l, place, depth, Scope::Holder)
                }
                (
                    "scope:holder.culture" | "county.holder.culture" | "holder.culture",
                    Value::List(l),
                ) => self.evaluate(l, place, depth, Scope::HolderCulture),
                ("terrain", Value::Word(w)) => place.terrain.as_ref().map(|t| t == w),
                ("is_county_capital", _) => Some(place.county_capital == yes),
                ("is_coastal", _) if yes_no => place.coastal.map(|v| v == yes),
                ("is_riverside_province", _) if yes_no => place.riverside.map(|v| v == yes),
                ("holding_is_city", _) => Some((place.holding == "city_holding") == yes),
                ("has_holding_type", Value::Word(w)) => Some(place.holding == *w),
                ("has_holding_type", _) => Some(false),
                ("has_building_or_higher", Value::Word(w)) => (place.buildings.is_some()
                    || place.main_building.is_some())
                .then(|| self.or_higher(place, w)),
                _ => None,
            });
        }
        all(&out)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Scope {
    Province,
    County,
    Culture,
    Holder,
    HolderCulture,
}
#[derive(Clone)]
enum Value {
    Missing,
    Word(String),
    Not(String),
    List(Vec<(String, Value)>),
}
fn all(values: &[Option<bool>]) -> Option<bool> {
    if values.contains(&Some(false)) {
        Some(false)
    } else if values.contains(&None) {
        None
    } else {
        Some(true)
    }
}
fn any(values: &[Option<bool>]) -> Option<bool> {
    if values.contains(&Some(true)) {
        Some(true)
    } else if values.contains(&None) {
        None
    } else {
        Some(false)
    }
}
fn parse(text: &str) -> Vec<(String, Value)> {
    fn block(tokens: &[&str], i: &mut usize) -> Vec<(String, Value)> {
        let mut out = Vec::new();
        while *i < tokens.len() && tokens[*i] != "}" {
            let key = tokens[*i].to_owned();
            let value = match (tokens.get(*i + 1), tokens.get(*i + 2)) {
                (Some(&"!="), Some(word)) => Value::Not((*word).into()),
                (Some(&"="), Some(&"{")) => {
                    *i += 3;
                    let list = block(tokens, i);
                    *i += 1;
                    out.push((key, Value::List(list)));
                    continue;
                }
                (Some(&"="), Some(word)) => Value::Word((*word).into()),
                _ => {
                    out.push((key, Value::Missing));
                    *i += 1;
                    continue;
                }
            };
            out.push((key, value));
            *i += 3;
        }
        out
    }
    let text = text.replace("?=", "=");
    let tokens: Vec<_> = rx!(r"!=|[{}=]|[^\s{}=!]+")
        .find_iter(&text)
        .map(|m| m.as_str())
        .collect();
    block(&tokens, &mut 0)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub fn names(list: &[&str]) -> Names {
        Arc::new(list.iter().map(|s| (*s).to_owned()).collect())
    }
    fn check(text: &str, place: &Place) -> Option<bool> {
        let mut rules = HostRules::default();
        rules
            .triggers
            .insert("castle_at".into(), "has_building_or_higher = castle_$LEVEL$".into());
        rules.next.insert("castle_01".into(), "castle_02".into());
        rules.condition(text, place)
    }
    #[test]
    fn conditions_are_true_false_or_unknown() {
        let place = Place {
            holding: "castle_holding".into(),
            main_building: Some("castle_02".into()),
            county_goods: Some(names(&["wool"])),
            coastal: None,
            riverside: Some(true),
            top_capital_county: Some(true),
            realm_border: Some(true),
            ..Place::default()
        };
        for (text, expected) in [
            ("always = no", Some(false)),
            ("holding_is_city = no", Some(true)),
            ("is_coastal = yes", None),
            ("OR = { is_coastal = yes is_riverside_province = yes }", Some(true)),
            ("NOT = { has_holding_type = castle_holding }", Some(false)),
            ("castle_at = { LEVEL = 01 }", Some(true)),
            ("castle_at = { LEVEL = 03 }", Some(false)),
            ("county = { has_potential_for_trade_good = trade_good:trade_good_wool }", Some(true)),
            ("county = { this != scope:holder.top_liege.capital_county }", Some(false)),
            (
                "county = { any_neighboring_county = { holder.top_liege != scope:holder.top_liege } }",
                Some(true),
            ),
            (
                "trigger_if = { limit = { holding_is_city = yes } always = no } trigger_else = { always = yes }",
                Some(true),
            ),
            ("culture = { has_cultural_parameter = x }", None),
            ("some_new_trigger = yes", None),
        ] {
            assert_eq!(check(text, &place), expected, "{text}");
        }
        assert_eq!(
            check(
                "culture = { has_cultural_parameter = x }",
                &place.with_every_parameter()
            ),
            Some(true)
        );
    }
    #[test]
    fn families_and_levels() {
        assert_eq!((family("castle_03"), level("castle_03")), ("castle", 3));
        assert_eq!((family("ananda_temple"), level("ananda_temple")), ("ananda_temple", 1));
        assert_eq!([1, 2, 3, 4, 5].map(HostRules::regular_slots), [2, 2, 3, 3, 4]);
    }
}
