//! Gathers what the save says about each province, for the game's construction conditions.
//! Ported from ck3-save-updater's district_lint.py, copyright (c) 2026 Dustin Darcy.
use super::super::Result;
use super::{
    host::{HostRules, Names, Parameters, Place},
    map::GameMap,
    realm::{Cultures, Land, cultures, government},
    text::{Block, NONE, State, capture, number, re, string},
};
use memchr::memmem;
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

pub struct Facts {
    pub place: Place,
    pub size_level: u32,
}
struct Title<'a> {
    holder: Option<&'a [u8]>,
    de_jure: Option<&'a [u8]>,
    duchy_capital: bool,
}
/// Facts for every province with a holding. `before_load` reads a save still in the 1.20
/// layout: its county capitals are the new game's, and the game will start every province
/// at size level 1.
pub fn province_facts(
    s: &State,
    rules: &HostRules,
    map: &GameMap,
    before_load: bool,
) -> Result<HashMap<Vec<u8>, Facts>> {
    let g = &s.g[..];
    let barony_province: HashMap<&[u8], u32> = map
        .baronies
        .iter()
        .map(|(b, p)| (b.as_bytes(), *p))
        .collect();
    // When two baronies name one province, the later one counts.
    let province_barony: HashMap<u32, &str> = map
        .baronies
        .iter()
        .map(|(b, p)| (*p, b.as_str()))
        .collect();
    let mut capitals: HashSet<u32> = HashSet::new();
    if before_load {
        capitals.extend(
            map.capitals
                .iter()
                .filter_map(|b| barony_province.get(b.as_bytes())),
        );
    }
    let mut titles = HashMap::new();
    let mut title_key = HashMap::new();
    for e in s.records("landed_titles/landed_titles")? {
        let text = e.text(g);
        let Some(key) = capture(re!(r#"\bkey="?([^\s"]+)"#), text) else {
            continue;
        };
        if !before_load
            && let Some(province) = barony_province.get(key)
            && re!(r"[^\w]capital_barony=yes").is_match(text)
        {
            capitals.insert(*province);
        }
        titles.insert(
            key,
            Title {
                holder: capture(re!(r"\n\tholder=(\d+)"), text),
                de_jure: capture(re!(r"\n\tde_jure_liege=(\d+)"), text),
                duchy_capital: memmem::find(text, b"duchy_capital_barony=yes").is_some(),
            },
        );
        title_key.insert(e.key(g), key);
    }
    let living = s.by_key("living")?;
    let people = Cultures::new(s)?;
    let land = Land::new(s)?;
    let mut innovations: HashMap<&[u8], Names> = HashMap::new();
    let mut parameters: HashMap<&[u8], Names> = HashMap::new();
    for culture in cultures(s)? {
        let text = culture.block.text(g);
        let known: HashSet<String> = culture
            .innovations
            .iter()
            .filter(|(_, done)| **done)
            .map(|(k, _)| string(k))
            .collect();
        let mut keys: Vec<String> = known.iter().cloned().collect();
        if let Some(list) = capture(re!(r"\btraditions=\{([^}]*)\}"), text) {
            keys.extend(
                re!(r"[\w\-]+")
                    .find_iter(list)
                    .map(|m| string(m.as_bytes())),
            );
        }
        keys.extend(
            re!(r#"\n\t+(?:ethos|heritage|language|martial_custom)="?([\w\-]+)"#)
                .captures_iter(text)
                .map(|m| string(&m[1])),
        );
        parameters.insert(
            culture.id,
            rules.parameters_of(keys.iter().map(String::as_str)),
        );
        innovations.insert(culture.id, Arc::new(known));
    }
    let mut county_culture = HashMap::new();
    for e in s.records("county_manager/counties")? {
        if let Some(culture) = capture(re!(r"\n\t\t\tculture=(\d+)"), e.text(g)) {
            county_culture.insert(e.key(g), culture);
        }
    }
    let districts = s.by_key("districts/database")?;
    let buildings = s.by_key("buildings/database")?;
    let standing = |district: &[u8]| -> Vec<String> {
        let list = districts
            .get(district)
            .and_then(|d| capture(re!(r"buildings=\{([^}]*)\}"), d.text(g)));
        re!(r"\d+")
            .find_iter(list.unwrap_or_default())
            .filter_map(|id| {
                let building = buildings.get(id.as_bytes())?;
                capture(re!(r#"type="?([a-z_0-9]+)"#), building.text(g))
            })
            .map(string)
            .collect()
    };
    let flags = |character: &Block| -> Option<Names> {
        map.government_flags
            .get(&string(government(character.text(g))))
            .cloned()
    };
    let known_parameters = |culture: Option<&[u8]>| {
        culture
            .and_then(|c| parameters.get(c))
            .map_or(Parameters::Unknown, |p| Parameters::Known(p.clone()))
    };
    let county_of = |barony: &str| map.barony_county.get(barony).map(String::as_str);
    let mut county_provinces: HashMap<&str, HashSet<u32>> = HashMap::new();
    for (barony, province) in &map.baronies {
        if let Some(county) = county_of(barony) {
            county_provinces
                .entry(county)
                .or_default()
                .insert(*province);
        }
    }
    // The top liege of every held county beside this one.
    let mut beside: HashMap<&str, HashSet<&[u8]>> = HashMap::new();
    let mut out = HashMap::new();
    for e in s.records("provinces")? {
        let text = e.text(g);
        let Some(id) = e.id(g).and_then(number::<u32>) else {
            continue;
        };
        let holding = re!(r"(?s)\n\t\tholding=\{(.*?)\n\t\t\}");
        let Some(body) = capture(holding, text) else {
            continue;
        };
        let Some(kind) = capture(re!(r#"\n\t\t\ttype="?(\w+)"#), body) else {
            continue;
        };
        let barony = province_barony.get(&id).copied();
        let game_county = barony.and_then(county_of);
        let mut built: HashSet<String> = HashSet::new();
        let slots = re!(
            r"\n\t\t\t(?:holding_district|resource_district|special_district|duchy_capital_district)=(\d+)"
        );
        let regular = capture(re!(r"\n\t\t\tdistricts=\{([^}]*)\}"), text).unwrap_or_default();
        for district in slots
            .captures_iter(text)
            .map(|m| m.get(1).unwrap().as_bytes())
            .chain(re!(r"\d+").find_iter(regular).map(|m| m.as_bytes()))
            .filter(|d| *d != NONE)
        {
            built.extend(standing(district));
        }
        let main = match capture(re!(r"\n\t\t\tholding_district=(\d+)"), text) {
            Some(district) => standing(district).into_iter().next(),
            None => {
                let mut old = re!(r#"type="?([a-z_0-9]+)"#)
                    .captures_iter(body)
                    .map(|m| string(&m[1]))
                    .filter(|b| !b.ends_with("_holding"))
                    .peekable();
                let main = old.peek().cloned();
                built.extend(old);
                main
            }
        };
        let title = barony.and_then(|b| titles.get(b.as_bytes()));
        let county_key = title.and_then(|t| title_key.get(t.de_jure?)).copied();
        let county = county_key.and_then(|k| titles.get(k));
        let duchy = county
            .and_then(|t| title_key.get(t.de_jure?))
            .and_then(|k| titles.get(k));
        let count = county.and_then(|t| t.holder);
        let baron = title
            .and_then(|t| t.holder)
            .filter(|c| living.contains_key(c));
        let ruler = baron.or(count).and_then(|c| living.get(c));
        let duchy_capital = title.and_then(|t| {
            // A republic's rule for this is not evaluated, so it stays unknown.
            let republic = count
                .and_then(|c| living.get(c))
                .and_then(flags)
                .is_some_and(|f| f.contains("government_is_republic"));
            (!(t.duchy_capital && republic)).then_some(
                t.duchy_capital && count.is_some() && count == duchy.and_then(|t| t.holder),
            )
        });
        let culture = county_key
            .and_then(|k| county_culture.get(k))
            .copied()
            .or_else(|| capture(re!(r"\n\t\tculture=(\d+)"), text));
        let top = baron.map(|c| land.top_liege(c));
        let top_capital = top
            .and_then(|t| land.capital.get(t))
            .and_then(|t| land.titles.get(t)?.key)
            .and_then(|k| county_of(std::str::from_utf8(k).ok()?));
        let realm_border = match (top, game_county, &map.water) {
            (Some(top), Some(county), Some(water)) => {
                let around = beside.entry(county).or_insert_with(|| {
                    county_provinces[county]
                        .iter()
                        .filter_map(|p| water.neighbours.get(p))
                        .flatten()
                        .filter_map(|p| county_of(province_barony.get(p)?))
                        .filter(|c| *c != county)
                        .collect::<HashSet<_>>()
                        .into_iter()
                        .filter_map(|c| land.holder_of(c.as_bytes()))
                        .map(|h| land.top_liege(h))
                        .collect()
                });
                Some(around.iter().any(|other| *other != top))
            }
            _ => None,
        };
        let size = capture(re!(r"\bprovince_size_level=(\d+)"), text).and_then(number);
        let place = Place {
            county_capital: capitals.contains(&id),
            holding: string(kind),
            county_goods: game_county
                .map(|c| map.county_goods.get(c).cloned().unwrap_or_default()),
            government_flags: ruler.and_then(flags),
            main_building: main,
            buildings: Some(Arc::new(built)),
            innovations: culture.and_then(|c| innovations.get(c).cloned()),
            duchy_capital,
            coastal: map.water.as_ref().and_then(|w| w.coastal(id)),
            riverside: map.water.as_ref().and_then(|w| w.riverside(id)),
            culture: known_parameters(culture),
            holder_culture: known_parameters(ruler.and_then(|c| people.of(c))),
            terrain: map.terrain(id),
            top_capital_county: game_county
                .zip(top_capital)
                .map(|(here, capital)| here == capital),
            realm_border,
        };
        let size_level = if before_load { 1 } else { size.unwrap_or(0) };
        out.insert(e.key(g).to_vec(), Facts { place, size_level });
    }
    Ok(out)
}
