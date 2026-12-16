//! Geography read from the installed game: titles, terrain, water and neighbouring provinces.
//! Ported from ck3-save-updater's mapdata.py and deadtitles.py, copyright (c) 2026 Dustin Darcy.
use super::super::{Result, fail};
use super::host::{Names, read_script, read_text, rx, script_files, top_blocks, words};
use std::{
    collections::{HashMap, HashSet},
    fs::File,
    io::BufReader,
    path::Path,
    sync::Arc,
};

#[derive(Default)]
pub struct Water {
    coastal: HashSet<u32>,
    riverside: HashSet<u32>,
    lakeside: HashSet<u32>,
    land: HashSet<u32>,
    pub neighbours: HashMap<u32, HashSet<u32>>,
}
impl Water {
    /// Whether the game counts a lake as coast is not known, so a lakeside province has no answer.
    pub fn coastal(&self, province: u32) -> Option<bool> {
        if self.coastal.contains(&province) {
            Some(true)
        } else {
            (self.land.contains(&province) && !self.lakeside.contains(&province)).then_some(false)
        }
    }
    pub fn riverside(&self, province: u32) -> Option<bool> {
        self.land
            .contains(&province)
            .then(|| self.riverside.contains(&province))
    }
}

pub struct GameMap {
    /// Barony and its province, in the order the files list them.
    pub baronies: Vec<(String, u32)>,
    pub barony_county: HashMap<String, String>,
    /// Each county's first barony, which is its capital.
    pub capitals: HashSet<String>,
    pub county_goods: HashMap<String, Names>,
    pub governments: HashSet<String>,
    pub government_flags: HashMap<String, Names>,
    terrain: HashMap<u32, String>,
    default_terrain: Option<String>,
    pub water: Option<Water>,
}
impl GameMap {
    pub fn load(game: &Path) -> Result<Self> {
        let common = game.join("common");
        let titles = common.join("landed_titles");
        let mut parents: Vec<(String, Option<String>)> = Vec::new();
        let mut known = HashSet::new();
        let mut baronies = Vec::new();
        let mut placed = HashSet::new();
        for file in script_files(&titles, false) {
            let text = read_script(&file)?;
            let tokens = tokens(&text);
            let mut stack: Vec<Option<&str>> = Vec::new();
            let mut i = 0;
            while i < tokens.len() {
                let token = tokens[i];
                let assigned = tokens.get(i + 1) == Some(&"=");
                if token == "{" {
                    stack.push(None);
                } else if token == "}" {
                    stack.pop();
                } else if assigned && tokens.get(i + 2) == Some(&"{") && is_title(token) {
                    if known.insert(token.to_owned()) {
                        let parent = stack.iter().flatten().next_back();
                        parents.push((token.into(), parent.map(|s| (*s).to_owned())));
                    }
                    stack.push(Some(token));
                    i += 3;
                    continue;
                } else if token == "province"
                    && assigned
                    && let Some(id) = tokens.get(i + 2).and_then(|t| t.parse().ok())
                    && let Some(barony) = stack.iter().flatten().next_back()
                    && barony.starts_with("b_")
                    && placed.insert((*barony).to_owned())
                {
                    baronies.push(((*barony).to_owned(), id));
                }
                i += 1;
            }
        }
        if baronies.is_empty() {
            return Err(fail("the CK3 folder has no title files"));
        }
        let mut first: HashMap<&str, String> = HashMap::new();
        for (title, parent) in &parents {
            if let Some(county) = parent
                && title.starts_with("b_")
                && county.starts_with("c_")
            {
                first.entry(county).or_insert_with(|| title.clone());
            }
        }
        let capitals = first.into_values().collect();
        let mut barony_county = HashMap::new();
        for file in script_files(&titles, true) {
            let text = read_script(&file)?;
            let mut county = None;
            for m in rx!(r"\b([cb]_[\w\-']+)\s*=\s*\{").captures_iter(&text) {
                let title = m[1].to_owned();
                if title.starts_with("c_") {
                    county = Some(title);
                } else if let Some(county) = &county {
                    barony_county.insert(title, county.clone());
                }
            }
        }
        let mut goods: HashMap<String, HashSet<String>> = HashMap::new();
        for file in script_files(&common.join("trade/county_potential_trade_goods"), true) {
            for (good, body) in top_blocks(&read_script(&file)?) {
                let good = good.strip_prefix("trade_good_").unwrap_or(good);
                if let Some(m) = rx!(r"\bcounties\s*=\s*\{([^{}]*)\}").captures(body) {
                    for county in words(&m[1]) {
                        goods.entry(county.into()).or_default().insert(good.into());
                    }
                }
            }
        }
        let mut governments = HashSet::new();
        let mut government_flags = HashMap::new();
        for file in script_files(&common.join("governments"), false) {
            let text = read_script(&file)?;
            for m in rx!(r"(?m)^(\w+_government)\s*=").captures_iter(&text) {
                governments.insert(m[1].to_owned());
            }
            for (key, body) in top_blocks(&text) {
                let flags = rx!(r"\bflags\s*=\s*\{([^{}]*)\}").captures(body);
                let flags: HashSet<String> = flags.map_or_else(HashSet::new, |m| {
                    words(&m[1]).map(Into::into).collect()
                });
                government_flags.insert(key.to_owned(), Arc::new(flags));
            }
        }
        let (terrain, default_terrain) = read_terrain(&common.join("province_terrain"))?;
        Ok(Self {
            baronies,
            barony_county,
            capitals,
            county_goods: goods.into_iter().map(|(k, v)| (k, Arc::new(v))).collect(),
            governments,
            government_flags,
            terrain,
            default_terrain,
            water: read_water(&game.join("map_data"))?,
        })
    }
    pub fn terrain(&self, province: u32) -> Option<String> {
        self.terrain
            .get(&province)
            .or(self.default_terrain.as_ref())
            .cloned()
    }
}
fn tokens(text: &str) -> Vec<&str> {
    rx!(r#""[^"]*"|[{}=]|[^\s{}="]+"#)
        .find_iter(text)
        .map(|m| m.as_str())
        .collect()
}
fn is_title(key: &str) -> bool {
    matches!(
        key.as_bytes(),
        [b'h' | b'e' | b'k' | b'd' | b'c' | b'b', b'_', ..]
    )
}
fn read_terrain(folder: &Path) -> Result<(HashMap<u32, String>, Option<String>)> {
    let mut terrain = HashMap::new();
    let mut default = None;
    for file in script_files(folder, false) {
        let text = read_script(&file)?;
        let tokens = tokens(&text);
        let mut depth = 0;
        for (i, token) in tokens.iter().enumerate() {
            match *token {
                "{" => depth += 1,
                "}" => depth -= 1,
                "=" if depth == 0 && i > 0 => {
                    let value = tokens.get(i + 1).map_or("", |v| v.trim_matches('"'));
                    if matches!(value, "" | "{" | "}" | "=") {
                        continue;
                    }
                    if let Ok(province) = tokens[i - 1].parse() {
                        terrain.insert(province, value.to_owned());
                    } else if tokens[i - 1] == "default_land" {
                        default = Some(value.to_owned());
                    }
                }
                _ => {}
            }
        }
    }
    Ok((terrain, default))
}

/// Coasts, river banks and neighbours, from the pixels of the province map.
fn read_water(folder: &Path) -> Result<Option<Water>> {
    let files = ["provinces.png", "definition.csv", "default.map"].map(|f| folder.join(f));
    if !files.iter().all(|f| f.is_file()) {
        return Ok(None);
    }
    let mut classes: HashMap<String, HashSet<u32>> = HashMap::new();
    for m in rx!(
        r"(?m)^\s*(sea_zones|river_provinces|lakes|impassable_seas)\s*=\s*(LIST|RANGE)\s*\{([^}]*)\}"
    )
    .captures_iter(&read_script(&files[2])?)
    {
        let ids: Vec<u32> = m[3]
            .split_whitespace()
            .filter_map(|n| n.parse().ok())
            .collect();
        let class = classes.entry(m[1].to_owned()).or_default();
        match &ids[..] {
            [a, b] if &m[2] == "RANGE" => class.extend(*a..=*b),
            _ if &m[2] == "LIST" => class.extend(ids),
            _ => {}
        }
    }
    let mut colors = HashMap::new();
    for line in read_text(&files[1])?.lines() {
        let n: Vec<Option<u32>> = line
            .split(';')
            .take(4)
            .map(|p| p.trim().parse().ok())
            .collect();
        if let [Some(id), Some(r), Some(g), Some(b)] = n[..] {
            colors.insert((r << 16) | (g << 8) | b, id);
        }
    }
    let mut reader = png::Decoder::new(BufReader::new(File::open(&files[0]).map_err(fail)?))
        .read_info()
        .map_err(fail)?;
    let info = reader.info();
    let width = info.width as usize;
    let channels = match (info.color_type, info.bit_depth) {
        (png::ColorType::Rgb, png::BitDepth::Eight) => 3,
        (png::ColorType::Rgba, png::BitDepth::Eight) => 4,
        _ => return Ok(None),
    };
    let mut above = vec![0u32; width];
    let mut row = vec![0u32; width];
    let mut seen = HashSet::new();
    let mut pairs = HashSet::new();
    let mut first_row = true;
    while let Some(line) = reader.next_row().map_err(fail)? {
        let (mut color, mut id) = (u32::MAX, 0);
        for (pixel, out) in line.data().chunks_exact(channels).zip(&mut row) {
            let next =
                (u32::from(pixel[0]) << 16) | (u32::from(pixel[1]) << 8) | u32::from(pixel[2]);
            if next != color {
                color = next;
                id = colors.get(&color).copied().unwrap_or(0);
                seen.insert(id);
            }
            *out = id;
        }
        let mut last = (0, 0);
        let mut touch = |a: u32, b: u32| {
            if a != b && (a, b) != last {
                last = (a, b);
                pairs.insert((a.min(b), a.max(b)));
            }
        };
        for pair in row.windows(2) {
            touch(pair[0], pair[1]);
        }
        if !first_row {
            for (a, b) in above.iter().zip(&row) {
                touch(*a, *b);
            }
        }
        first_row = false;
        std::mem::swap(&mut above, &mut row);
    }
    let mut water = Water {
        land: seen
            .into_iter()
            .filter(|id| *id != 0 && !classes.values().any(|c| c.contains(id)))
            .collect(),
        ..Water::default()
    };
    for (a, b) in &pairs {
        for (land, other) in [(*a, *b), (*b, *a)] {
            if !water.land.contains(&land) {
                continue;
            }
            for (class, side) in [
                ("sea_zones", &mut water.coastal),
                ("river_provinces", &mut water.riverside),
                ("lakes", &mut water.lakeside),
            ] {
                if classes.get(class).is_some_and(|c| c.contains(&other)) {
                    side.insert(land);
                }
            }
        }
    }
    // Straits and other crossings the map files add.
    let crossings = folder.join("adjacencies.csv");
    if crossings.is_file() {
        for line in read_text(&crossings)?.lines() {
            let mut parts = line.split(';').map(|p| p.trim().parse::<u32>());
            if let (Some(Ok(a)), Some(Ok(b))) = (parts.next(), parts.next()) {
                pairs.insert((a, b));
            }
        }
    }
    for (a, b) in pairs {
        if water.land.contains(&a) && water.land.contains(&b) {
            water.neighbours.entry(a).or_default().insert(b);
            water.neighbours.entry(b).or_default().insert(a);
        }
    }
    Ok(Some(water))
}
