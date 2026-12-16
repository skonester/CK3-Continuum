//! Writes 1.20 buildings, wonders, baronies and roads in the form CK3 1.21 keeps.
//! Ported from ck3-save-updater's carry_1_21.py and roads.py, copyright (c) 2026 Dustin Darcy.
use super::super::Result;
use super::{
    Report,
    facts::Facts,
    host::{District, HostRules, Kind, family, level},
    map::GameMap,
    text::{
        Block, Edits, Holding, NONE, State, capture, digits, field, field_value, match_brace,
        number, re, string,
    },
};
use memchr::memmem;
use std::collections::{BTreeMap, HashMap, HashSet};

pub type AllFacts = HashMap<Vec<u8>, Facts>;

/// New building and district rows, each with a row index nothing else uses.
struct Rows {
    building: u32,
    district: u32,
    buildings: String,
    districts: String,
}
impl Rows {
    fn new(s: &State) -> Result<Self> {
        Ok(Self {
            building: s.next_index("buildings/database")? - 1,
            district: s.next_index("districts/database")? - 1,
            buildings: String::new(),
            districts: String::new(),
        })
    }
    fn building(&mut self, key: &str) -> u32 {
        self.building += 1;
        let id = self.building;
        self.buildings
            .push_str(&format!("\t\t{id}={{\n\t\t\ttype={key}\n\t\t}}\n"));
        id
    }
    fn district(&mut self, key: &str, buildings: &[&str], province: &[u8]) -> u32 {
        let ids: Vec<_> = buildings
            .iter()
            .map(|b| self.building(b).to_string())
            .collect();
        self.district += 1;
        let id = self.district;
        self.districts.push_str(&format!(
            "\t\t{id}={{\n\t\t\tbuildings={{ {} }}\n\t\t\ttype={key}\n\t\t\towner={}\n\t\t}}\n",
            ids.join(" "),
            string(province)
        ));
        id
    }
    fn write(&self, s: &State, edits: &mut Edits) -> Result<()> {
        edits.append_rows(s, "buildings", &self.buildings)?;
        edits.append_rows(s, "districts", &self.districts)
    }
}
/// Whether the holding already has `slot=<id>`.
fn filled(holding: &[u8], slot: &str) -> bool {
    let needle = format!("\t{slot}=");
    memmem::find_iter(holding, &needle).any(|at| {
        holding
            .get(at + needle.len())
            .is_some_and(u8::is_ascii_digit)
    })
}
/// The holding's ordinary `buildings` list, in order.
fn building_list(holding: &Holding) -> Result<Option<Vec<String>>> {
    let Some(m) = re!(r"\n\t\t\tbuildings=\{").find(holding.body) else {
        return Ok(None);
    };
    let end = match_brace(holding.body, m.end() - 1, holding.body.len());
    let end = end.unwrap_or(holding.body.len());
    Ok(Some(types(&holding.body[m.end()..end])))
}
fn types(text: &[u8]) -> Vec<String> {
    re!(r#"\{\s*type="?([^\s"}]+)"#)
        .captures_iter(text)
        .map(|m| string(&m[1]))
        .collect()
}
fn main_buildings(source: &State) -> Result<HashMap<&[u8], Vec<String>>> {
    let mut out = HashMap::new();
    for h in source.holdings()? {
        if let Some(list) = building_list(&h)? {
            out.insert(h.id, list);
        }
    }
    Ok(out)
}

/// Wonders, great works and unique duchy buildings, each as the district named for it.
pub fn wonders(
    s: &State,
    source: &State,
    host: &HostRules,
    report: &mut Report,
) -> Result<Option<State>> {
    let mut built: HashMap<&[u8], Vec<String>> = HashMap::new();
    for h in source.holdings()? {
        let mut keys: Vec<String> = re!(
            r#"\n\t\t\t(?:special_building|duchy_capital_building|great_building)=\{[^{}]*?\btype="?([^\s"}]+)"#
        )
        .captures_iter(h.body)
        .map(|m| string(&m[1]))
        .collect();
        for key in building_list(&h)?.unwrap_or_default() {
            let special = host.wonder_district(&key).is_some_and(|d| {
                matches!(host.districts[d].kind, Kind::Special | Kind::DuchyCapital)
            });
            if special && !keys.contains(&key) {
                keys.push(key);
            }
        }
        if !keys.is_empty() {
            built.insert(h.id, keys);
        }
    }
    let mut rows = Rows::new(s)?;
    let mut edits = Edits::default();
    for h in s.holdings()? {
        for key in built.get(h.id).into_iter().flatten() {
            let Some(name) = host.wonder_district(key) else {
                report.left(key, "1.21 has no district for it");
                continue;
            };
            let district = &host.districts[name];
            if !matches!(district.kind, Kind::Special | Kind::DuchyCapital) {
                report.left(key, "its district is not a special one");
                continue;
            }
            let (slot, typed) = match district.file.as_str() {
                "great_districts.txt" => ("great_district", true),
                "duchy_capital_districts.txt" => ("duchy_capital_district", false),
                _ => ("special_district", true),
            };
            if filled(h.body, slot) {
                report.left(key, "the slot is already filled");
                continue;
            }
            let verdict = host.building_in(key, name);
            if verdict.ok == Some(false) {
                report.left(key, &verdict.why);
                continue;
            }
            let id = rows.district(name, &[key.as_str()], h.id);
            let mut line = format!("\n\t\t\t{slot}={id}");
            if typed {
                line.push_str(&format!("\n\t\t\t{slot}_type={name}"));
            }
            edits.insert(h.after_type(), line);
            report.edited += 1;
        }
    }
    finish(s, rows, edits, report.edited)
}
fn finish(s: &State, rows: Rows, mut edits: Edits, written: u32) -> Result<Option<State>> {
    if written == 0 {
        return Ok(None);
    }
    rows.write(s, &mut edits)?;
    edits.apply(&s.g).map(Some)
}

/// Duchy-capital buildings, where the province may hold a duchy-capital district.
pub fn duchy_capitals(
    s: &State,
    source: &State,
    host: &HostRules,
    facts: &AllFacts,
    report: &mut Report,
) -> Result<Option<State>> {
    let duchy: BTreeMap<&str, (&District, &str)> = host
        .districts
        .iter()
        .filter(|(_, d)| d.kind == Kind::DuchyCapital)
        .filter_map(|(k, d)| Some((k.as_str(), (d, d.primary.as_deref()?))))
        .collect();
    let mut old: HashMap<&[u8], Vec<String>> = HashMap::new();
    for h in source.holdings()? {
        let mut keys = types(h.body);
        keys.retain(|k| {
            duchy
                .values()
                .any(|(d, primary)| d.buildings.contains(k) && k != primary)
                || family(k) == "tax_assessor"
        });
        if !keys.is_empty() {
            old.insert(h.id, keys);
        }
    }
    let mut rows = Rows::new(s)?;
    let mut edits = Edits::default();
    for h in s.holdings()? {
        for key in old.get(h.id).into_iter().flatten() {
            if filled(h.body, "duchy_capital_district") {
                report.left(key, "the holding already has a duchy-capital district");
                continue;
            }
            let Some(f) = facts.get(h.id) else {
                report.left(key, "nothing is known about this province");
                continue;
            };
            let mut why = "no 1.21 duchy-capital district lists it".to_owned();
            let mut written = false;
            for (name, (district, primary)) in &duchy {
                if !district.buildings.contains(key) {
                    continue;
                }
                let refused = [
                    host.district_enabled(name, &f.place),
                    host.building_legal(primary, name, primary, &f.place),
                    host.building_legal(key, name, primary, &f.place),
                ]
                .into_iter()
                .find(|v| !v.legal());
                if let Some(verdict) = refused {
                    why = verdict.why;
                    continue;
                }
                let id = rows.district(name, &[*primary, key.as_str()], h.id);
                edits.insert(
                    h.after_type(),
                    format!("\n\t\t\tduchy_capital_district={id}"),
                );
                report.edited += 1;
                written = true;
                break;
            }
            if !written {
                report.left(key, &why);
            }
        }
    }
    finish(s, rows, edits, report.edited)
}

/// 1.20 family, 1.21 district, trade good, and the smaller building another district can hold.
const RESOURCES: [(&str, &str, &str, &str); 4] = [
    ("elephant_pens", "ivory_district", "ivory", "ivory_camp"),
    ("logging_camps", "forestry_district", "wood", "minor_forestry"),
    ("orchards", "fruit_district", "fruit", "fruit_gardens"),
    ("quarries", "stone_district", "stone", "stone_cutters"),
];

/// Quarries, logging camps, orchards and elephant pens, into the province's resource slot.
pub fn resource_districts(
    s: &State,
    source: &State,
    host: &HostRules,
    facts: &AllFacts,
    report: &mut Report,
) -> Result<Option<State>> {
    let g = &s.g[..];
    let mut old: HashMap<&[u8], BTreeMap<usize, u32>> = HashMap::new();
    for h in source.holdings()? {
        for m in re!(r#"\{\s*type="?([a-z_]+)_(\d+)"#).captures_iter(h.body) {
            let found = RESOURCES.iter().position(|r| *r.0.as_bytes() == m[1]);
            if let (Some(i), Some(tier)) = (found, number::<u32>(&m[2])) {
                let best = old.entry(h.id).or_default().entry(i).or_default();
                *best = tier.max(*best);
            }
        }
    }
    let districts = s.by_key("districts/database")?;
    let buildings = s.by_key("buildings/database")?;
    let primary_at = |district: &str, tier: u32, f: &Facts| -> Option<String> {
        let primary = host.districts.get(district)?.primary.as_deref()?;
        let line = primary.rsplit_once('_').map_or(primary, |p| p.0);
        // Higher tiers need innovations no converted culture has.
        (1..=tier.min(2))
            .map(|n| format!("{line}_{n}"))
            .rfind(|k| host.building_legal(k, district, k, &f.place).legal())
    };
    let mut rows = Rows::new(s)?;
    let mut edits = Edits::default();
    for h in s.holdings()? {
        let (Some(families), Some(f)) = (old.get(h.id), facts.get(h.id)) else {
            continue;
        };
        let has_good = |i: usize| {
            let goods = f.place.county_goods.as_ref();
            goods.is_some_and(|g| g.contains(RESOURCES[i].2))
        };
        let mut able = Vec::new();
        for (i, tier) in families {
            if has_good(*i) {
                able.push((RESOURCES[*i], *tier));
            } else {
                report.left(
                    RESOURCES[*i].0,
                    "the county has no potential for its trade good",
                );
            }
        }
        if able.is_empty() {
            continue;
        }
        let Some(slot) = capture(re!(r"\n\t\t\tresource_district=(\d+)"), h.body) else {
            let [((name, district, ..), tier)] = able[..] else {
                for ((name, ..), _) in &able {
                    report.left(name, "several resources for one empty slot");
                }
                continue;
            };
            let Some(primary) = primary_at(district, tier, f) else {
                report.left(name, "its district's main building is not allowed here");
                continue;
            };
            let id = rows.district(district, &[primary.as_str()], h.id);
            edits.insert(h.after_type(), format!("\n\t\t\tresource_district={id}"));
            report.edited += 1;
            continue;
        };
        let Some(entry) = districts.get(slot) else {
            for ((name, ..), _) in &able {
                report.left(name, "the resource slot holds no known district");
            }
            continue;
        };
        let body = entry.text(g);
        let current = capture(re!(r"\btype=([a-z_]+)"), body).map(string);
        let list = re!(r"buildings=\{([^}]*)\}")
            .captures(body)
            .and_then(|m| m.get(1));
        let ids: Vec<&[u8]> = list.map_or_else(Vec::new, |l| {
            re!(r"\d+")
                .find_iter(l.as_bytes())
                .map(|m| m.as_bytes())
                .collect()
        });
        let kind = re!(r#"type="?([a-z_0-9]+)"#);
        let mut standing: Vec<String> = ids
            .iter()
            .filter_map(|id| capture(kind, buildings.get(*id)?.text(g)))
            .map(string)
            .collect();
        for ((name, district, _, minor), tier) in able {
            if current.as_deref() == Some(district) {
                // The same district is raised to the old tier.
                if let Some(primary) = primary_at(district, tier, f)
                    && let Some(now) = standing.first()
                    && level(&primary) > level(now)
                    && let Some(building) = ids.first().and_then(|id| buildings.get(*id))
                    && let Some(m) = kind.find(building.text(g))
                {
                    edits.replace(
                        building.open + m.start(),
                        building.open + m.end(),
                        format!("type={primary}"),
                    );
                    report.edited += 1;
                }
                continue;
            }
            // Another district keeps its place and takes the game's smaller building.
            let smaller = format!("{minor}_1");
            let holds = current
                .as_ref()
                .and_then(|c| host.districts.get(c))
                .is_some_and(|d| d.buildings.contains(&smaller));
            let room = standing
                .first()
                .is_some_and(|p| host.building_slots(p) >= standing.len());
            let (true, true, Some(list), Some(current)) = (holds, room, list, &current) else {
                report.left(name, "the district in the slot has no room for it");
                continue;
            };
            let verdict = host.building_legal(&smaller, current, &standing[0], &f.place);
            if !verdict.legal() {
                report.left(name, &verdict.why);
                continue;
            }
            let id = rows.building(&smaller);
            edits.insert(entry.open + list.end(), format!(" {id} "));
            report.edited += 1;
            standing.push(smaller);
        }
    }
    finish(s, rows, edits, report.edited)
}

/// Each holding's main building back at the tier it had in 1.20.
pub fn holding_tiers(
    s: &State,
    source: &State,
    host: &HostRules,
    report: &mut Report,
) -> Result<Option<State>> {
    let g = &s.g[..];
    let mains = main_buildings(source)?;
    let districts = s.by_key("districts/database")?;
    let buildings = s.by_key("buildings/database")?;
    // Unlike a district's, a main building without a number is below the first tier.
    let tier = |key: &str| if family(key) == key { 0 } else { level(key) };
    let mut edits = Edits::default();
    for h in s.holdings()? {
        let (Some(old), Some(district)) = (
            mains.get(h.id),
            capture(re!(r"\bholding_district=(\d+)"), h.body).and_then(|d| districts.get(d)),
        ) else {
            continue;
        };
        let body = district.text(g);
        let (Some(kind), Some(first)) = (
            capture(re!(r"\btype=(\w+)"), body),
            capture(re!(r"buildings=\{\s*(\d+)"), body).and_then(|b| buildings.get(b)),
        ) else {
            continue;
        };
        let Some(m) = re!(r"\btype=(\S+)")
            .captures(first.text(g))
            .and_then(|m| m.get(1))
        else {
            continue;
        };
        let now = string(m.as_bytes());
        let Some(key) = old.iter().find(|k| family(k) == family(&now)) else {
            continue;
        };
        if tier(key) <= tier(&now) {
            continue;
        }
        let verdict = host.building_in(key, &string(kind));
        if !verdict.legal() {
            report.left(key, &verdict.why);
            continue;
        }
        edits.replace(
            first.open + m.start(),
            first.open + m.end(),
            key.as_bytes(),
        );
        report.edited += 1;
    }
    (report.edited > 0).then(|| edits.apply(g)).transpose()
}

/// The hand-maintained table of what each 1.20 building family became, in its own order.
struct Successors(HashMap<&'static str, (usize, Vec<(&'static str, &'static str)>)>);
impl Successors {
    fn load() -> Self {
        let rows = include_str!("data/successors-1.21.tsv")
            .lines()
            .filter(|l| !l.starts_with('#'))
            .enumerate()
            .map(|(i, line)| {
                let (family, list) = line.split_once('\t').unwrap_or((line, ""));
                let list = list.split(',').filter_map(|s| s.trim().split_once(':'));
                (family, (i, list.collect()))
            });
        Self(rows.collect())
    }
}
/// What a holding spent on a 1.20 building: the gold of its tier and every tier below it.
fn invested() -> HashMap<String, f64> {
    let costs: HashMap<&str, f64> = include_str!("data/costs-1.20.1.2.tsv")
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split_once('\t'))
        .filter_map(|(k, v)| Some((k, v.trim().parse().ok()?)))
        .collect();
    costs
        .iter()
        .map(|(key, cost)| {
            let line = family(key);
            let total = if line == *key {
                *cost
            } else {
                let width = key.len() - line.len() - 1;
                (1..=level(key))
                    .map(|i| format!("{line}_{i:0width$}"))
                    .map(|k| costs.get(k.as_str()).copied().unwrap_or(0.0))
                    .sum()
            };
            ((*key).to_owned(), total)
        })
        .collect()
}

/// A written size sits in the middle of its level, where a month's drift cannot drop it.
const SIZE_OFFSET: u32 = 50;
const MAX_SIZE_LEVEL: u32 = 10;
fn grow(g: &[u8], province: &Block, level: u32, edits: &mut Edits) {
    let body = province.text(g);
    let size = level * 100 + SIZE_OFFSET;
    let value = re!(r"\bprovince_size_value=([\d.]+)").captures(body);
    let now = re!(r"\bprovince_size_level=(\d+)").captures(body);
    if let (Some(value), Some(now)) = (value, now) {
        for (m, text) in [(value, size), (now, level)] {
            let m = m.get(1).unwrap();
            edits.replace(
                province.open + m.start(),
                province.open + m.end(),
                text.to_string(),
            );
        }
        return;
    }
    let (indent, at) = match re!(r"\n(\t+)fort_level=").captures(body) {
        Some(m) => (string(&m[1]), m.get(0).unwrap().start() + 1),
        None => {
            let line = memchr::memchr(b'\n', body).unwrap_or(0);
            ("\t\t".into(), line + 1)
        }
    };
    edits.insert(
        province.open + at,
        format!("{indent}province_size_value={size}\n{indent}province_size_level={level}\n"),
    );
}

/// Regular buildings, as regular districts in the holding's empty slots. `insert` writes into a
/// save CK3 has not converted yet, whose holdings have no district line.
pub fn districts(
    s: &State,
    source: &State,
    host: &HostRules,
    facts: &AllFacts,
    insert: bool,
    report: &mut Report,
) -> Result<Option<State>> {
    let g = &s.g[..];
    let table = Successors::load();
    let invested = invested();
    let mains = main_buildings(source)?;
    let holding_lines: HashSet<&str> = host
        .districts
        .values()
        .filter(|d| d.kind == Kind::Holding)
        .filter_map(|d| Some(family(d.primary.as_deref()?)))
        .collect();
    let line_of = |district: &str| -> &[String] {
        let primary = host
            .districts
            .get(district)
            .and_then(|d| d.primary.as_deref());
        primary.map_or(&[], |p| host.chain(family(p)))
    };
    let primary_for = |district: &str, needed: u32| -> Option<&String> {
        let line = line_of(district);
        line.iter().find(|k| level(k) >= needed).or(line.last())
    };
    let needs = |key: &str| host.level_required.get(key).copied().unwrap_or(1);
    let (mut grown, mut kept_locked) = (0u32, 0u32);
    let mut rows = Rows::new(s)?;
    let mut edits = Edits::default();
    for h in s.holdings()? {
        let line = re!(r"\bdistricts=\{([^{}]*)\}").captures(h.body);
        let (Some(f), Some(list)) = (facts.get(h.id), mains.get(h.id)) else {
            continue;
        };
        if line.is_none() && !insert {
            continue;
        }
        // The game gives every held holding two regular slots when it converts the save.
        let slots: Vec<&[u8]> = line.as_ref().map_or(vec![NONE, NONE], |m| {
            let list = m.get(1).unwrap().as_bytes();
            list.split(u8::is_ascii_whitespace)
                .filter(|s| !s.is_empty())
                .collect()
        });
        if slots.iter().any(|s| *s != NONE) {
            continue;
        }
        let free = f.place.with_every_parameter();
        // District, and the old and new key of each building in it.
        let mut plan: Vec<(&str, Vec<(&str, &str)>)> = Vec::new();
        let mut locked = HashSet::new();
        for old in list {
            let line = family(old);
            if holding_lines.contains(line) || host.wonder_district(old).is_some() {
                continue;
            }
            let Some((_, successors)) = table.0.get(line).filter(|r| !r.1.is_empty()) else {
                report.left(line, "1.21 has no successor for it");
                continue;
            };
            let (mut found, mut only_locked, mut why) = (None, None, String::new());
            for (building, district) in successors {
                if !host.district_enabled(district, &f.place).legal() {
                    why = format!("{district} is not enabled here");
                    continue;
                }
                let chain = host.chain(building);
                let (Some(top), Some(primary)) = (chain.last(), primary_for(district, 1)) else {
                    why = format!("{building} is not in this game");
                    continue;
                };
                let wanted = level(old).min(level(top));
                let key = chain.iter().find(|k| level(k) >= wanted).unwrap_or(top);
                let primary = primary_for(district, needs(key)).unwrap_or(primary);
                let verdict = host.building_legal(key, district, primary, &f.place);
                if verdict.legal() {
                    found = Some((*district, key.as_str()));
                    break;
                }
                why = verdict.why;
                if only_locked.is_none()
                    && host.only_culture_refuses(key, district, primary, &f.place)
                {
                    only_locked = Some((*district, key.as_str()));
                }
            }
            if found.is_none() && only_locked.is_some() {
                // The game keeps a building its culture could not build new.
                found = only_locked;
                locked.extend(only_locked.map(|l| l.1));
                kept_locked += 1;
            }
            let Some((district, key)) = found else {
                report.left(line, &why);
                continue;
            };
            match plan.iter_mut().find(|p| p.0 == district) {
                Some(p) => p.1.push((old, key)),
                None => plan.push((district, vec![(old, key)])),
            }
        }
        let tiers = |pairs: &[(&str, &str)]| pairs.iter().map(|p| level(p.0)).sum::<u32>();
        let position = |name: &str| plan.iter().position(|p| p.0 == name);
        if let (Some(villages), Some(urban)) = (
            position("villages_district"),
            position("urban_housing_district"),
        ) {
            let weight = |i: usize| (tiers(&plan[i].1), plan[i].1.len());
            let lose = if weight(urban) < weight(villages) {
                urban
            } else {
                villages
            };
            for (old, _) in plan.remove(lose).1 {
                report.left(
                    family(old),
                    "villages and urban housing are not built together",
                );
            }
        }
        let cost = |pairs: &[(&str, &str)]| -> f64 {
            let gold = pairs.iter().map(|p| invested.get(p.0));
            gold.map(|c| c.copied().unwrap_or(0.0)).sum()
        };
        let order = |pairs: &[(&str, &str)]| {
            let rows = pairs.iter().map(|p| table.0.get(family(p.0)));
            rows.map(|r| r.map_or(9999, |r| r.0)).min()
        };
        plan.sort_by(|(_, a), (_, b)| {
            cost(b)
                .total_cmp(&cost(a))
                .then_with(|| tiers(b).cmp(&tiers(a)))
                .then_with(|| b.len().cmp(&a.len()))
                .then_with(|| order(a).cmp(&order(b)))
        });
        let mut decided: Vec<(&str, Vec<&str>, Vec<&str>)> = Vec::new();
        for (district, mut pairs) in plan {
            let needed = pairs.iter().map(|p| needs(p.1)).max().unwrap_or(1);
            let Some(primary) = primary_for(district, needed) else {
                continue;
            };
            pairs.sort_by_key(|p| std::cmp::Reverse(level(p.0)));
            let (mut keep, mut kept) = (vec![primary.as_str()], Vec::new());
            for (old, key) in pairs {
                let place = if locked.contains(key) {
                    &free
                } else {
                    &f.place
                };
                let verdict = host.building_legal(key, district, primary, place);
                if !verdict.legal() {
                    report.left(family(old), &verdict.why);
                } else if kept.len() >= host.building_slots(primary) {
                    report.left(family(old), "its district has no free building slot");
                } else {
                    keep.push(key);
                    kept.push(old);
                }
            }
            if !kept.is_empty() {
                decided.push((district, keep, kept));
            }
        }
        let mut limit = HostRules::regular_slots(f.size_level);
        if decided.len() > limit {
            let size = (f.size_level..=MAX_SIZE_LEVEL)
                .find(|l| HostRules::regular_slots(*l) >= decided.len())
                .unwrap_or(MAX_SIZE_LEVEL);
            grow(g, &h.province, size, &mut edits);
            grown += 1;
            limit = HostRules::regular_slots(size);
        }
        let mut ids = Vec::new();
        for (i, (district, keep, kept)) in decided.iter().enumerate() {
            if i >= limit {
                for old in kept {
                    report.left(family(old), "the province has no free district slot");
                }
                continue;
            }
            ids.push(rows.district(district, keep, h.id).to_string());
        }
        if ids.is_empty() {
            continue;
        }
        report.edited += ids.len() as u32;
        ids.extend(slots.iter().skip(ids.len()).map(|s| string(s)));
        let text = format!("districts={{ {} }}", ids.join(" "));
        match line {
            Some(m) => {
                let m = m.get(0).unwrap();
                edits.replace(h.start + m.start(), h.start + m.end(), text);
            }
            None => edits.insert(h.after_type(), format!("\n\t\t\t{text}")),
        }
    }
    if grown > 0 {
        report.note(format!(
            "{grown} settlements raised in size to hold their districts"
        ));
    }
    if kept_locked > 0 {
        report.note(format!(
            "{kept_locked} buildings kept though their culture could not build them new"
        ));
    }
    finish(s, rows, edits, report.edited)
}

fn title_key<'a>(g: &'a [u8], title: &Block) -> Option<&'a [u8]> {
    let head = &g[title.open..title.close.min(title.open + 400)];
    capture(re!(r#"\bkey="?([\w\-']+)"#), head)
}
fn any_government(character: &[u8]) -> Option<&[u8]> {
    capture(re!(r#"\bgovernment="?(\w+)"#), character)
}
fn government_of<'a>(s: &'a State, living: &HashMap<&[u8], Block>, id: &[u8]) -> &'a [u8] {
    living
        .get(id)
        .and_then(|c| any_government(c.text(&s.g)))
        .unwrap_or(b"none")
}
/// Baronies 1.21 moved to another county, back from that county's holder to the old holder.
pub fn baronies(
    s: &State,
    source: &State,
    map: &GameMap,
    report: &mut Report,
) -> Result<Option<State>> {
    let (g, w) = (&s.g[..], &source.g[..]);
    let titles = s.by_key("landed_titles/landed_titles")?;
    let mut by_key = HashMap::new();
    for e in s.records("landed_titles/landed_titles")? {
        if let Some(key) = title_key(g, &e) {
            by_key.insert(key, e.key(g));
        }
    }
    let living = s.by_key("living")?;
    let old_living = source.by_key("living")?;
    let government = |id: &[u8]| government_of(s, &living, id);
    // The contract levels the game itself writes for each pair of governments.
    let mut levels: HashMap<(&[u8], &[u8]), Vec<(&[u8], u32)>> = HashMap::new();
    for e in s.records("vassal_contracts/database")? {
        let text = e.text(g);
        if let (Some(vassal), Some(liege), Some(level)) = (
            capture(re!(r"\bvassal=(\d+)"), text),
            capture(re!(r"\bliege=(\d+)"), text),
            re!(r"\blevels=\{[^}]*\}").find(text).map(|m| m.as_bytes()),
        ) && living.contains_key(vassal)
            && living.contains_key(liege)
        {
            let seen = levels
                .entry((government(vassal), government(liege)))
                .or_default();
            match seen.iter_mut().find(|l| l.0 == level) {
                Some(l) => l.1 += 1,
                None => seen.push((level, 1)),
            }
        }
    }
    let holder = |id: &[u8]| field_value(titles.get(id)?.text(g), "holder");
    struct Item<'a> {
        title: &'a [u8],
        liege: &'a [u8],
    }
    let mut wanted: Vec<(&[u8], Vec<Item>)> = Vec::new();
    for e in source.records("landed_titles/landed_titles")? {
        let Some(key) = title_key(w, &e).filter(|k| k.starts_with(b"b_")) else {
            continue;
        };
        let Some(old) = field_value(e.text(w), "holder") else {
            continue;
        };
        let Some(title) = by_key.get(key).copied() else {
            report.left("baronies", "not in 1.21");
            continue;
        };
        let Some(now) = holder(title).filter(|n| *n != old) else {
            continue;
        };
        let county = std::str::from_utf8(key)
            .ok()
            .and_then(|k| map.barony_county.get(k))
            .and_then(|c| by_key.get(c.as_bytes()));
        // Only the conversion's own signature: the new county's holder has it.
        if county.and_then(|c| holder(c)) != Some(now) {
            continue;
        }
        if !living.contains_key(old) {
            report.left("baronies", "the old holder is not alive in this save");
            continue;
        }
        if !living.contains_key(now) {
            report.left("baronies", "the county's holder is not alive in this save");
            continue;
        }
        let item = Item { title, liege: now };
        match wanted.iter_mut().find(|w| w.0 == old) {
            Some(w) => w.1.push(item),
            None => wanted.push((old, vec![item])),
        }
    }
    let date = capture(re!(r"\bdate=(\d+\.\d+\.\d+)"), &g[..g.len().min(4096)]);
    let date = date.map_or_else(|| "1.1.1".into(), string);
    let mut next = s.next_index("vassal_contracts/database")?;
    let mut edits = Edits::default();
    let mut rows = String::new();
    // Titles leaving and joining a character's domain, and new contracts per liege.
    let mut gone: BTreeMap<&[u8], Vec<&[u8]>> = BTreeMap::new();
    let mut joined: BTreeMap<&[u8], Vec<&[u8]>> = BTreeMap::new();
    let mut contracts: BTreeMap<&[u8], Vec<String>> = BTreeMap::new();
    let mut uncontracted = 0;
    for (old, items) in wanted {
        let count = items.len() as u32;
        let person = living[old];
        let text = person.text(g);
        let Some(landed) = re!(r"\n([ \t]*)landed_data=\{").captures(text) else {
            report.left_many("baronies", "the old holder has no land data", count);
            continue;
        };
        let own = any_government(text);
        let landless = !re!(r"\bdomain=\{[^}]*\}").is_match(text);
        let was = government_of(source, &old_living, old);
        if landless {
            let defined =
                was != b"none" && map.governments.contains(std::str::from_utf8(was).unwrap_or(""));
            if own.is_none() && !defined {
                report.left_many(
                    "baronies",
                    "the old holder's government is not in 1.21",
                    count,
                );
                continue;
            }
            let indent = format!("\n{}\t", string(&landed[1]));
            let ids: Vec<String> = items.iter().map(|i| string(i.title)).collect();
            let mut add = format!("{indent}domain={{ {} }}", ids.join(" "));
            if !re!(r"\bgovernment=").is_match(text) {
                add.push_str(&format!("{indent}government={}", string(was)));
            }
            if !re!(r"\brealm_capital=").is_match(text) {
                let capital = old_living
                    .get(old)
                    .and_then(|c| capture(re!(r"\brealm_capital=(\d+)"), c.text(w)))
                    .map(string)
                    .filter(|c| ids.contains(c))
                    .unwrap_or_else(|| ids[0].clone());
                add.push_str(&format!("{indent}realm_capital={capital}"));
            }
            edits.insert(person.open + landed.get(0).unwrap().end(), add);
        }
        for item in items {
            gone.entry(item.liege).or_default().push(item.title);
            let title = &titles[item.title];
            let (start, end) = field(title.text(g), "holder").unwrap();
            edits.replace(title.open + start, title.open + end, old);
            report.edited += 1;
            if !landless {
                // A holder with other land keeps their own liege.
                joined.entry(old).or_default().push(item.title);
                continue;
            }
            let pair = (own.unwrap_or(was), government(item.liege));
            // The most common levels; the first seen on a tie.
            let best = levels
                .get(&pair)
                .into_iter()
                .flatten()
                .rev()
                .max_by_key(|l| l.1);
            let Some((level, _)) = best else {
                uncontracted += 1;
                continue;
            };
            rows.push_str(&format!(
                "\t\t{next}={{\n\t\t\tvassal={}\n\t\t\tliege={}\n\t\t\tdate={date}\n\t\t\tliege_dynasty_date=1.1.1\n\t\t\t{}\n\t\t}}\n",
                string(old),
                string(item.liege),
                string(level)
            ));
            contracts
                .entry(item.liege)
                .or_default()
                .push(next.to_string());
            next += 1;
        }
    }
    if report.edited == 0 {
        return Ok(None);
    }
    if uncontracted > 0 {
        report.note(format!(
            "{uncontracted} baronies returned without a contract: the game writes none for those governments"
        ));
    }
    let people: HashSet<&[u8]> = gone.keys().chain(joined.keys()).copied().collect();
    for id in people {
        let person = living[id];
        let Some(m) = re!(r"\bdomain=\{([^}]*)\}").captures(person.text(g)) else {
            continue;
        };
        let m = m.get(1).unwrap();
        let empty = Vec::new();
        let (gone, joined) = (
            gone.get(id).unwrap_or(&empty),
            joined.get(id).unwrap_or(&empty),
        );
        let mut now: Vec<&[u8]> = m
            .as_bytes()
            .split(u8::is_ascii_whitespace)
            .filter(|t| !t.is_empty() && !gone.contains(t))
            .collect();
        for title in joined {
            if !now.contains(title) {
                now.push(title);
            }
        }
        edits.replace(
            person.open + m.start(),
            person.open + m.end(),
            [b" ", &now.join(&b' ')[..], b" "].concat(),
        );
    }
    for (liege, ids) in contracts {
        let person = living[liege];
        let text = person.text(g);
        match re!(r"\n(\s*)vassal_contracts=\{").find(text) {
            Some(m) => edits.insert(person.open + m.end(), format!(" {}", ids.join(" "))),
            None => {
                let indent = capture(re!(r"\n(\s*)\S"), text).unwrap_or(b"\t");
                edits.insert(
                    person.open + 1,
                    format!(
                        "\n{}vassal_contracts={{ {} }}",
                        string(indent),
                        ids.join(" ")
                    ),
                );
            }
        }
    }
    edits.append_rows(s, "vassal_contracts", &rows)?;
    edits.apply(g).map(Some)
}

/// The reference's roads, into a save that has none. Trade route links are left to the game.
pub fn roads(
    s: &State,
    reference: &State,
    defined: &HashSet<String>,
    report: &mut Report,
) -> Result<Option<State>> {
    let (g, r) = (&s.g[..], &reference.g[..]);
    let has_rows = |s: &State| -> Result<bool> {
        Ok(s.records("roads/database")?
            .iter()
            .any(|e| digits(e.key(&s.g))))
    };
    if has_rows(s)? {
        report.note("the save already has roads, so they were kept".into());
        return Ok(None);
    }
    let target = s.locate("roads/database")?;
    if target.is_none() && s.locate("roads")?.is_some() {
        report.note("the save's road section has an unknown layout".into());
        return Ok(None);
    }
    let mut rows = Vec::new();
    for e in reference.records("roads/database")? {
        if e.id(r).is_none() {
            continue;
        }
        let body = &r[e.open + 1..e.close];
        let kind = capture(re!(r##"\btype="?([^\s={}#"]+)"##), body).map_or("?".into(), string);
        if !defined.contains(&kind) {
            report.left(&kind, "this game does not define the road");
            continue;
        }
        rows.extend_from_slice(b"\t\t");
        rows.extend_from_slice(e.key(r));
        rows.extend_from_slice(b"={");
        rows.extend_from_slice(
            &re!(r"\n?[ \t]*trade_routes=\{[^{}]*\}").replace_all(body, &b""[..]),
        );
        rows.extend_from_slice(b"}\n");
        report.edited += 1;
    }
    if report.edited == 0 {
        report.note("the reference has no roads".into());
        return Ok(None);
    }
    let mut edits = Edits::default();
    match target {
        Some(b) => edits.replace(b.open + 1, b.close, [b"\n", &rows[..], b"\t"].concat()),
        None => edits.insert(
            g.len(),
            [b"roads={\n\tdatabase={\n", &rows[..], b"\t}\n}\n"].concat(),
        ),
    }
    edits.apply(g).map(Some)
}

/// 1.21 renamed the development innovations to prosperity; its own conversion drops the old keys.
pub fn prosperity(s: &State, report: &mut Report) -> Result<Option<State>> {
    let g = &s.g[..];
    let mut edits = Edits::default();
    for e in s.records("culture_manager/cultures")? {
        let text = e.text(g);
        let have: HashSet<u8> = re!(r#"type="?innovation_prosperity_0([1-4])"#)
            .captures_iter(text)
            .map(|m| m[1][0])
            .collect();
        for m in re!(r#"(type|fascination_marker)="?innovation_(development)_0([1-4])"#)
            .captures_iter(text)
        {
            if m[1] == *b"type" && have.contains(&m[3][0]) {
                report.left("innovations", "the culture already has the new one");
                continue;
            }
            let m = m.get(2).unwrap();
            edits.replace(e.open + m.start(), e.open + m.end(), &b"prosperity"[..]);
            report.edited += 1;
        }
    }
    (report.edited > 0).then(|| edits.apply(g)).transpose()
}
