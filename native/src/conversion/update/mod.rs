//! 1.20 -> 1.21. `prepare` writes what CK3's own conversion would drop into a 1.20 save, which
//! CK3 1.21 then loads and converts; `repair` fills what is still missing in the resulting save.
//! A Rust port of ck3-save-updater, copyright (c) 2026 Dustin Darcy
//! (https://github.com/djdarcy/ck3-save-updater), PolyForm Noncommercial 1.0.0.
mod carry;
mod faces;
mod facts;
mod gene_tables;
mod genes;
mod host;
mod lookups;
mod map;
mod realm;
mod repair;
mod text;

use super::{LIMIT, Problems, Result, compatibility, container, fail, hash, read_game};
use crate::inspect;
use facts::province_facts;
use host::{HostRules, read_script, rx, script_files, top_blocks};
use map::GameMap;
use napi::{Env, Task, bindgen_prelude::AsyncTask};
use napi_derive::napi;
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, OpenOptions},
    io::{Read, Write},
    path::Path,
    time::Instant,
};
use text::{State, capture, re, string};

const PREPARE: &str = "prepare-1.20-to-1.21";
const REPAIR: &str = "repair-1.21";
const MAX_NOTES: usize = 40;

#[napi(object)]
pub struct UpdateRule {
    pub id: String,
    pub name: String,
    pub edited: u32,
    /// What the rule found but could not write.
    pub left: u32,
    pub notes: Vec<String>,
}
#[napi(object)]
pub struct UpdateResult {
    pub profile: String,
    pub source_sha256: String,
    pub output_sha256: String,
    pub reference_sha256: String,
    pub witness_sha256: Option<String>,
    pub source_gamestate_sha256: String,
    pub output_gamestate_sha256: String,
    pub output_bytes: f64,
    pub output_verified: bool,
    pub elapsed_ms: f64,
    pub rules: Vec<UpdateRule>,
    /// What could not be carried over, for the player.
    pub problems: Vec<String>,
    pub compatibility_before: compatibility::CompatibilityReport,
    pub compatibility_after: compatibility::CompatibilityReport,
}

#[derive(Default)]
pub struct Report {
    pub edited: u32,
    notes: Vec<String>,
    left: HashMap<(String, String), u32>,
}
impl Report {
    fn note(&mut self, text: String) {
        self.notes.push(text);
    }
    fn left(&mut self, what: &str, why: &str) {
        self.left_many(what, why, 1);
    }
    fn left_many(&mut self, what: &str, why: &str, count: u32) {
        *self.left.entry((what.into(), why.into())).or_default() += count;
    }
    fn finish(self, id: &str, name: &str) -> UpdateRule {
        let mut left: Vec<_> = self.left.into_iter().collect();
        left.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        let total = left.iter().map(|l| l.1).sum();
        let mut notes = self.notes;
        notes.extend(
            left.into_iter()
                .map(|((what, why), n)| format!("{n} {what} not written: {why}")),
        );
        if notes.len() > MAX_NOTES {
            let more = notes.len() - MAX_NOTES;
            notes.truncate(MAX_NOTES);
            notes.push(format!("{more} more"));
        }
        UpdateRule {
            id: id.into(),
            name: name.into(),
            edited: self.edited,
            left: total,
            notes,
        }
    }
}

struct Run {
    state: State,
    rules: Vec<UpdateRule>,
}
impl Run {
    fn rule(
        &mut self,
        id: &str,
        name: &str,
        rule: impl FnOnce(&State, &mut Report) -> Result<Option<State>>,
    ) -> Result<()> {
        let mut report = Report::default();
        // A rule this save is too unusual for is left out. CK3's own conversion decides instead.
        let next = match rule(&self.state, &mut report) {
            Ok(next) => next,
            Err(error) => {
                self.rules.push(UpdateRule {
                    id: id.into(),
                    name: name.into(),
                    edited: 0,
                    left: 1,
                    notes: vec![format!("Skipped: {}", error.reason)],
                });
                return Ok(());
            }
        };
        if let Some(next) = next {
            self.state = next;
        }
        self.rules.push(report.finish(id, name));
        Ok(())
    }
}

fn road_types(game: &Path) -> Result<HashSet<String>> {
    let mut out = HashSet::new();
    for file in script_files(&game.join("common/roads/road_types"), true) {
        let text = read_script(&file)?;
        out.extend(top_blocks(&text).into_iter().map(|b| b.0.to_owned()));
    }
    Ok(out)
}
fn innovation_eras(game: &Path) -> Result<HashMap<String, String>> {
    let mut out = HashMap::new();
    for file in script_files(&game.join("common/culture/innovations"), false) {
        for (key, body) in top_blocks(&read_script(&file)?) {
            if key.contains("innovation_")
                && let Some(m) = rx!(r"culture_era\s*=\s*(culture_era_\w+)").captures(body)
            {
                out.insert(key.to_owned(), m[1].to_owned());
            }
        }
    }
    Ok(out)
}
/// The prefix in a title's key, and the type it stands for.
fn title_prefixes(game: &Path) -> Result<HashMap<String, String>> {
    let mut out = HashMap::new();
    for file in script_files(&game.join("common/title_types"), false) {
        for (key, body) in top_blocks(&read_script(&file)?) {
            if let Some(m) = rx!(r"(?m)^\s*prefix\s*=\s*(\w+)").captures(body) {
                out.insert(m[1].to_owned(), key.to_owned());
            }
        }
    }
    Ok(out)
}
/// `game` is the installed game's `game` folder, `user` its folder in Documents.
fn run(
    state: State,
    reference: &State,
    witness: Option<&State>,
    game: &Path,
    user: Option<&Path>,
    keep_mods: bool,
) -> Result<(State, Vec<UpdateRule>)> {
    let host = HostRules::load(game)?;
    let map = GameMap::load(game)?;
    let roads = road_types(game)?;
    let mut run = Run {
        state,
        rules: Vec::new(),
    };
    let Some(old) = witness else {
        run.rule("R19", "Faces", |s, r| {
            faces::faces(s, reference, game, user, keep_mods, r)
        })?;
        if !keep_mods {
            run.rule("mods", "Mods removed", faces::forget_mods)?;
        }
        run.rule("R53", "Prosperity innovations", carry::prosperity)?;
        run.rule("R33", "Wonders", |s, r| carry::wonders(s, s, &host, r))?;
        run.rule("R34", "Roads", |s, r| carry::roads(s, reference, &roads, r))?;
        run.rule("R41", "Districts and buildings", |s, r| {
            let facts = province_facts(s, &host, &map, true)?;
            carry::districts(s, s, &host, &facts, true, r)
        })?;
        run.rule("R48", "Duchy capital buildings", |s, r| {
            let facts = province_facts(s, &host, &map, true)?;
            carry::duchy_capitals(s, s, &host, &facts, r)
        })?;
        run.rule("baronies", "Baronies and their counties", lookups::baronies)?;
        return Ok((run.state, run.rules));
    };
    let eras = innovation_eras(game)?;
    let prefixes = title_prefixes(game)?;
    run.rule("cultures", "Cultures", |s, r| {
        lookups::cultures(s, reference, r)
    })?;
    run.rule("faiths", "Faiths", |s, r| lookups::faiths(s, game, r))?;
    run.rule("R35", "Wonders", |s, r| carry::wonders(s, old, &host, r))?;
    run.rule("R36", "Roads", |s, r| carry::roads(s, reference, &roads, r))?;
    run.rule("R37", "Baronies", |s, r| carry::baronies(s, old, &map, r))?;
    run.rule("R38", "Title types", |s, r| {
        repair::title_types(s, reference, &prefixes, r)
    })?;
    run.rule("R39", "Empty cooldowns", repair::empty_cooldowns)?;
    run.rule("R40", "Province sizes", |s, r| {
        repair::province_sizes(s, reference, r)
    })?;
    run.rule("R47", "New innovations", |s, r| {
        repair::innovations(s, reference, &eras, r)
    })?;
    run.rule("R44", "Holding levels", |s, r| {
        carry::holding_tiers(s, old, &host, r)
    })?;
    run.rule("R45", "Duchy capital buildings", |s, r| {
        let facts = province_facts(s, &host, &map, false)?;
        carry::duchy_capitals(s, old, &host, &facts, r)
    })?;
    run.rule("R46", "Resource districts", |s, r| {
        let facts = province_facts(s, &host, &map, false)?;
        carry::resource_districts(s, old, &host, &facts, r)
    })?;
    run.rule("R42", "Districts and buildings", |s, r| {
        let facts = province_facts(s, &host, &map, false)?;
        carry::districts(s, old, &host, &facts, false, r)
    })?;
    run.rule("R51", "People without a culture", |s, r| {
        repair::headless_cultures(s, reference, r)
    })?;
    run.rule("R52", "Counties without a culture", |s, r| {
        repair::county_cultures(s, reference, r)
    })?;
    run.rule("R55", "Claims on lost land", |s, r| {
        repair::lost_land(s, old, &map, r)
    })?;
    run.rule("baronies", "Baronies and their counties", lookups::baronies)?;
    run.rule("blanks", "Leftovers 1.21 could not read", lookups::blanks)?;
    Ok((run.state, run.rules))
}

fn read(path: &str, what: &str) -> Result<Vec<u8>> {
    let mut raw = Vec::new();
    fs::File::open(path)
        .map_err(|e| fail(format!("{what}: {e}")))?
        .take((LIMIT + 1) as u64)
        .read_to_end(&mut raw)
        .map_err(fail)?;
    if raw.len() > LIMIT {
        return Err(fail(format!("{what} exceeds 512 MiB")));
    }
    Ok(raw)
}
fn file_hash(path: &str) -> Result<String> {
    let mut digest = Sha256::new();
    std::io::copy(&mut fs::File::open(path).map_err(fail)?, &mut digest).map_err(fail)?;
    Ok(format!("{:x}", digest.finalize()))
}
/// The value of a `meta_data` field, which comes before everything else in a save.
fn meta<'a>(game: &'a [u8], pattern: &regex::bytes::Regex) -> &'a [u8] {
    capture(pattern, &game[..game.len().min(4 << 20)]).unwrap_or_default()
}
fn version(game: &[u8]) -> String {
    string(meta(game, re!(r#"(?m)^\s*version="?([\d.]+)"#)))
}
fn date(game: &[u8]) -> String {
    string(meta(game, re!(r#"(?m)^\s*meta_date="?(-?\d+\.\d+\.\d+)"#)))
}
/// Just past the `meta_data` block.
fn meta_end(s: &State) -> Result<usize> {
    Ok(s.locate("meta_data")?.map_or(0, |b| b.close + 1))
}
fn expect_version(game: &[u8], wanted: &str, what: &str) -> Result<()> {
    let found = version(game);
    if found != wanted && !found.starts_with(&format!("{wanted}.")) {
        return Err(fail(format!(
            "the {what} must be a CK3 {wanted} save; this one is {found}"
        )));
    }
    Ok(())
}

fn update(task: &UpdateTask) -> Result<UpdateResult> {
    let start = Instant::now();
    let repair = match task.mode.as_str() {
        PREPARE => false,
        REPAIR => true,
        _ => return Err(fail("unknown 1.21 update step")),
    };
    let game_folder = Path::new(&task.game_dir);
    if !game_folder.join("common/districts").is_dir() {
        return Err(fail("the CK3 folder is not an installed CK3 1.21"));
    }
    let raw = read(&task.input, "campaign")?;
    let source_hash = hash(&raw);
    let (header, outer, game) = read_game(&raw)?;
    drop(raw);
    let source_game_hash = hash(&game);
    if source_game_hash != task.expected {
        return Err(fail("source changed since inspection; inspect it again"));
    }
    expect_version(&game, if repair { "1.21" } else { "1.20" }, "campaign")?;
    let raw = read(&task.reference, "reference")?;
    let reference_hash = hash(&raw);
    let (_, _, reference) = read_game(&raw)?;
    expect_version(&reference, "1.21", "reference")?;
    let (witness_hash, witness) = match (repair, &task.witness) {
        (false, _) => (None, None),
        (true, None) => return Err(fail("the 1.20 save from before the update is required")),
        (true, Some(path)) => {
            let raw = read(path, "1.20 save")?;
            let witness_hash = hash(&raw);
            let (_, _, witness) = read_game(&raw)?;
            expect_version(&witness, "1.20", "earlier save")?;
            if date(&witness) != date(&game) {
                return Err(fail(format!(
                    "the 1.20 save is dated {} and the 1.21 save {}; a repair would overwrite what was played in between",
                    date(&witness),
                    date(&game)
                )));
            }
            (Some(witness_hash), Some(State::new(witness)?))
        }
    };
    let before = compatibility::audit(&game)?;
    let reference = State::new(reference)?;
    let state = State::new(game)?;
    let after_meta = outer.len() - meta_end(&state)?.min(outer.len());
    let (state, rules) = run(
        state,
        &reference,
        witness.as_ref(),
        game_folder,
        task.user_dir.as_deref().map(Path::new),
        task.keep_mods,
    )?;
    drop((reference, witness));
    // The rules may edit `meta_data`, and the save repeats it in front.
    let outer_end = meta_end(&state)? + after_meta;
    let next = state.g;
    if next.len() > LIMIT {
        return Err(fail("the updated save exceeds 512 MiB"));
    }
    let outer = next
        .get(..outer_end)
        .ok_or_else(|| fail("the update cut the save's metadata short"))?
        .to_vec();
    let problems = Problems::default();
    for rule in &rules {
        if let Some(why) = rule.notes.first().and_then(|n| n.strip_prefix("Skipped: ")) {
            problems.add(&format!("{} could not be updated", rule.name), why);
        }
    }
    let after = compatibility::audit(&next)?;
    for ((code, path), count) in &after.errors {
        let known = before.errors.get(&(code.clone(), path.clone()));
        if *count > known.copied().unwrap_or(0) {
            problems.add(
                "The new save has a problem the old one didn't",
                format!("{code}: {path}"),
            );
        }
    }
    let next_hash = hash(&next);
    let encoded = container(header, &outer, &next)?;
    let (_, _, verified) = read_game(&encoded)?;
    if verified != next {
        return Err(fail("container round-trip mismatch"));
    }
    drop(verified);
    if file_hash(&task.input)? != source_hash {
        return Err(fail("source changed during conversion"));
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&task.output)
        .map_err(fail)?;
    file.write_all(&encoded).map_err(fail)?;
    file.sync_all().map_err(fail)?;
    drop(file);
    if inspect(&task.output, LIMIT as u32)?.gamestate_sha256 != next_hash {
        return Err(fail("output readback hash mismatch"));
    }
    Ok(UpdateResult {
        profile: task.mode.clone(),
        source_sha256: source_hash,
        output_sha256: hash(&encoded),
        reference_sha256: reference_hash,
        witness_sha256: witness_hash,
        source_gamestate_sha256: source_game_hash,
        output_gamestate_sha256: next_hash,
        output_bytes: encoded.len() as f64,
        output_verified: true,
        elapsed_ms: start.elapsed().as_secs_f64() * 1000.0,
        rules,
        problems: problems.list(),
        compatibility_before: before.report,
        compatibility_after: after.report,
    })
}

pub struct UpdateTask {
    input: String,
    output: String,
    expected: String,
    mode: String,
    reference: String,
    game_dir: String,
    witness: Option<String>,
    user_dir: Option<String>,
    keep_mods: bool,
}
#[napi]
impl Task for UpdateTask {
    type Output = UpdateResult;
    type JsValue = UpdateResult;
    fn compute(&mut self) -> Result<Self::Output> {
        update(self)
    }
    fn resolve(&mut self, _env: Env, output: Self::Output) -> Result<Self::JsValue> {
        Ok(output)
    }
}
#[napi]
pub fn update_save(
    input: String,
    output: String,
    expected: String,
    mode: String,
    reference: String,
    game_dir: String,
    witness: Option<String>,
    user_dir: Option<String>,
    keep_mods: Option<bool>,
) -> AsyncTask<UpdateTask> {
    AsyncTask::new(UpdateTask {
        input,
        output,
        expected,
        mode,
        reference,
        game_dir,
        witness,
        user_dir,
        keep_mods: keep_mods.unwrap_or(false),
    })
}
