//! R19: every face in a save, carried to the gene layout of the game and the mods the launcher turns on.
//! Ported from ck3-save-updater's dna.py and rules/faces.py, copyright (c) 2026 Dustin Darcy.
use super::{
    Report,
    gene_tables::TABLES,
    genes::{Fit, Folder, Gene, Layout, Outcome, Plan, load_genes, tail_plan},
    text::{Edits, State, capture, re, string},
};
use crate::conversion::Result;
use memchr::{memchr, memmem};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

const SECTIONS: [&str; 3] = ["living", "dead_unprunable", "characters/dead_prunable"];
/// The share of undefined template bytes from which the source layout is probably not the save's.
const WRONG_LAYOUT_SHARE: f64 = 0.001;
/// How many faces decide between an installed build and a built-in table.
const FIT_FACES: usize = 3000;

type Spec = Vec<(String, Folder)>;

/// The Workshop folder of the Steam library the game is in.
fn workshop(game: &Path) -> Option<PathBuf> {
    let steamapps = game.parent()?.parent()?.parent()?;
    Some(steamapps.join("workshop/content/1158310"))
}
/// A launcher entry (`mod/ugc_123.mod`) to its mod's folder.
fn resolve_mod(entry: &str, user: Option<&Path>, game: &Path) -> Option<PathBuf> {
    let listed = user.and_then(|user| {
        let raw = fs::read(user.join(entry)).ok()?;
        let path = capture(re!(r#"(?m)^\s*path\s*=\s*"([^"]*)""#), &raw)?;
        Some(user.join(string(path)))
    });
    let dir = match listed {
        Some(dir) => dir,
        None => {
            let id = entry.strip_prefix("mod/ugc_")?.strip_suffix(".mod")?;
            if !super::text::digits(id.as_bytes()) {
                return None;
            }
            workshop(game)?.join(id)
        }
    };
    dir.is_dir().then_some(dir)
}
fn stem(entry: &str) -> &str {
    let name = entry.rsplit('/').next().unwrap_or(entry);
    name.strip_suffix(".mod").unwrap_or(name)
}
fn mod_name(dir: &Path, fallback: &str) -> String {
    fs::read(dir.join("descriptor.mod"))
        .ok()
        .and_then(|raw| capture(re!(r#"(?m)^\s*name\s*=\s*"([^"]*)""#), &raw).map(string))
        .unwrap_or_else(|| fallback.to_owned())
}
/// The mods the launcher turns on, in load order. `enabled_mods` is a flat list of strings.
fn enabled_mods(user: Option<&Path>) -> Vec<String> {
    let Some(raw) = user.and_then(|u| fs::read(u.join("dlc_load.json")).ok()) else {
        return Vec::new();
    };
    let Some(list) = capture(re!(r#""enabled_mods"\s*:\s*\[([^\]]*)\]"#), &raw) else {
        return Vec::new();
    };
    re!(r#""([^"]*)""#)
        .captures_iter(list)
        .map(|m| string(&m[1]).replace("\\/", "/"))
        .collect()
}

struct SourceMods {
    spec: Spec,
    /// The same mods with a built-in table wherever one stands in for an installed one.
    tables: Option<Spec>,
    missing: Vec<String>,
}
/// The face mods the save lists: the installed build, or a built-in table when it is not installed.
fn source_mods(meta: &[u8], user: Option<&Path>, game: &Path) -> SourceMods {
    let (mut spec, mut tables, mut both, mut missing) = (Vec::new(), Vec::new(), false, Vec::new());
    for m in re!(r#""(mod/[^"]+\.mod)""#).captures_iter(meta) {
        let entry = string(&m[1]);
        let table = TABLES
            .iter()
            .find(|t| t.stands_in.contains(&entry.as_str()))
            .map(|t| (t.name.to_owned(), Folder::Table(t)));
        match (resolve_mod(&entry, user, game), table) {
            (Some(dir), table) if Folder::has_genes(&dir) => {
                let installed = (mod_name(&dir, stem(&entry)), Folder::Disk(dir));
                both |= table.is_some();
                tables.push(table.unwrap_or_else(|| installed.clone()));
                spec.push(installed);
            }
            (Some(_), _) => {}
            (None, Some(table)) => {
                tables.push(table.clone());
                spec.push(table);
            }
            (None, None) => missing.push(stem(&entry).to_owned()),
        }
    }
    SourceMods {
        spec,
        tables: both.then_some(tables),
        missing,
    }
}
/// The installed mods outside the target layout that define any of `genes`.
fn installed_defining(
    genes: &HashSet<&str>,
    target: &Layout,
    user: Option<&Path>,
    game: &Path,
) -> Result<Vec<String>> {
    let real = |p: &Path| fs::canonicalize(p).unwrap_or_else(|_| p.to_owned());
    let loaded: HashSet<PathBuf> = target
        .spec
        .iter()
        .filter_map(|(_, folder)| match folder {
            Folder::Disk(dir) => Some(real(dir)),
            Folder::Table(_) => None,
        })
        .collect();
    let mut out = Vec::new();
    let roots = [workshop(game), user.map(|u| u.join("mod"))];
    for dirs in roots.iter().flatten().flat_map(fs::read_dir) {
        for dir in dirs.flatten().map(|d| d.path()) {
            if !dir.is_dir() || loaded.contains(&real(&dir)) || !Folder::has_genes(&dir) {
                continue;
            }
            let name = mod_name(&dir, &dir.file_name().unwrap().to_string_lossy());
            let own = load_genes(&[(name.clone(), Folder::Disk(dir))])?;
            if own.iter().any(|g| genes.contains(g.name.as_str())) {
                out.push(name);
            }
        }
    }
    out.sort();
    out.dedup();
    Ok(out)
}

/// The plans for one source layout: its own, and one for faces with a later build's extra genes.
struct Plans {
    own: Plan,
    tail: Option<(usize, Plan)>,
}
impl Plans {
    fn new(source: &Layout, target: &Layout) -> Result<Self> {
        Ok(Self {
            own: Plan::new(source, target),
            tail: tail_plan(source, target)?,
        })
    }
    fn translate(&self, face: &[u8], fit: &mut Fit) -> (Outcome, usize) {
        match &self.tail {
            Some((length, plan)) if *length == face.len() => plan.translate(face, fit),
            _ => self.own.translate(face, fit),
        }
    }
    fn misread(&self, g: &[u8], people: &[(usize, usize)]) -> u64 {
        let mut fit = Fit::default();
        for (start, end) in people.iter().take(FIT_FACES) {
            self.translate(&g[*start..*end], &mut fit);
        }
        fit.undefined
    }
}

/// Each character's own face: where its value starts and ends.
fn people(s: &State) -> Result<Vec<(usize, usize)>> {
    let mut out = Vec::new();
    for section in SECTIONS {
        for person in s.records(section)? {
            let text = person.text(&s.g);
            let (Some(_), Some(line)) = (person.id(&s.g), memchr(b'\n', text)) else {
                continue;
            };
            let tabs = text[line + 1..].iter().take_while(|b| **b == b'\t').count();
            let mut needle = text[line..line + 1 + tabs].to_vec();
            needle.extend_from_slice(b"dna=\"");
            let Some(at) = memmem::find(text, &needle) else {
                continue;
            };
            let start = at + needle.len();
            if let Some(len) = memchr(b'"', &text[start..]) {
                out.push((person.open + start, person.open + start + len));
            }
        }
    }
    Ok(out)
}

/// `user` is the game's folder in Documents, which says which mods the launcher turns on. Without
/// `keep_mods` the faces become plain CK3's, whatever the launcher has on.
pub fn faces(
    s: &State,
    reference: &State,
    game: &Path,
    user: Option<&Path>,
    keep_mods: bool,
    r: &mut Report,
) -> Result<Option<State>> {
    let g = &s.g;
    let Some(meta) = s.locate("meta_data")? else {
        return Ok(None);
    };
    let version = super::version(g);
    let line = version.split('.').take(2).collect::<Vec<_>>().join(".");
    let vanilla = match TABLES
        .iter()
        .find(|t| t.game_lines.contains(&line.as_str()))
    {
        Some(table) => Folder::Table(table),
        None => Folder::Disk(game.to_owned()),
    };
    let with_vanilla = |mods: Spec| [vec![("CK3".to_owned(), vanilla.clone())], mods].concat();
    let listed = source_mods(meta.text(g), user, game);
    let mut source = Layout::new(with_vanilla(listed.spec))?;
    let plain = ("CK3".to_owned(), Folder::Disk(game.to_owned()));
    let (mut enabled, mut not_found) = (Vec::new(), Vec::new());
    for entry in enabled_mods(user) {
        match resolve_mod(&entry, user, game) {
            Some(dir) if Folder::has_genes(&dir) => {
                enabled.push((mod_name(&dir, stem(&entry)), Folder::Disk(dir)));
            }
            Some(_) => {}
            None => not_found.push(stem(&entry).to_owned()),
        }
    }
    if !keep_mods && !enabled.is_empty() {
        let on: Vec<&str> = enabled.iter().map(|m| m.0.as_str()).collect();
        r.note(format!(
            "Turn off {} in the CK3 launcher before you load this save. It changes portraits, and CK3 would replace every face",
            on.join(", ")
        ));
        enabled.clear();
    }
    if keep_mods && !not_found.is_empty() {
        r.note(format!(
            "The launcher turns on mods that were not found: {}",
            not_found.join(", ")
        ));
    }
    enabled.insert(0, plain);
    let target = Layout::new(enabled)?;
    if source.genes.is_empty() || target.genes.is_empty() {
        r.note("The CK3 folder has no face genes, so faces were left as they are".into());
        return Ok(None);
    }
    let people = people(s)?;
    let mut plans = Plans::new(&source, &target)?;
    if let Some(tables) = listed.tables {
        // An installed mod that has changed since the save was made misreads its faces.
        let other = Layout::new(with_vanilla(tables))?;
        let other_plans = Plans::new(&other, &target)?;
        if other_plans.misread(g, &people) < plans.misread(g, &people) {
            r.note("The faces fit an older build of a portrait mod, and were read that way".into());
            (source, plans) = (other, other_plans);
        }
    }

    let mut p = Edits::default();
    let (mut fit, mut cut, mut unread) = (Fit::default(), 0, 0);
    let own: HashSet<usize> = people.iter().map(|f| f.0).collect();
    let elsewhere = re!(r#"dna="([^"]*)""#)
        .captures_iter(g)
        .filter_map(|m| m.get(1))
        .map(|m| (m.start(), m.end()))
        .filter(|f| !own.contains(&f.0));
    for (start, end) in people.iter().copied().chain(elsewhere) {
        let (outcome, extra) = plans.translate(&g[start..end], &mut fit);
        cut += u32::from(extra > 0);
        unread += u32::from(matches!(outcome, Outcome::Shorter | Outcome::Unreadable));
        match outcome {
            Outcome::Translated(new) => {
                p.replace(start, end, new);
                r.edited += 1;
            }
            Outcome::Shorter => r.left("faces", "too short for the mods the save lists"),
            Outcome::Unreadable => r.left("faces", "not readable"),
            Outcome::Same => {}
        }
    }
    let schema = re!(r"(?m)^\t*portraits_version=(\d+)");
    if let Some(wanted) = capture(
        schema,
        reference
            .locate("meta_data")?
            .map_or(&[], |b| b.text(&reference.g)),
    ) {
        for found in schema.captures_iter(g).filter_map(|m| m.get(1)) {
            if found.as_bytes() != wanted {
                p.replace(found.start(), found.end(), wanted);
            }
        }
    }

    let misfit = fit.undefined as f64 >= fit.read as f64 * WRONG_LAYOUT_SHARE && fit.undefined > 0;
    if cut + unread > 0 || misfit {
        // The mods the save lists are the only clue to how its faces were written.
        let why = if listed.missing.is_empty() {
            "a portrait mod has probably changed since the save was made".to_owned()
        } else {
            format!(
                "a portrait mod the campaign used is probably missing ({})",
                listed.missing.join(", ")
            )
        };
        r.note(format!(
            "Some faces could not be read properly and may look different: {why}"
        ));
    }
    let dropped: Vec<&Gene> = source
        .genes
        .iter()
        .filter(|gene| !target.carries(&gene.name))
        .collect();
    if !dropped.is_empty() {
        let mut from: Vec<&str> = dropped.iter().map(|gene| gene.src.as_str()).collect();
        from.sort_unstable();
        from.dedup();
        let names = dropped.iter().map(|gene| gene.name.as_str()).collect();
        let off = if keep_mods {
            installed_defining(&names, &target, user, game)?
        } else {
            Vec::new()
        };
        r.note(if off.is_empty() {
            format!(
                "Faces will look a little different, because {} of their details came from {}",
                dropped.len(),
                from.join(", ")
            )
        } else {
            format!(
                "Faces will look a little different, because {} of their details need {}, which is off in the CK3 launcher. To keep them, turn it on and convert your original save again",
                dropped.len(),
                off.join(", ")
            )
        });
    }
    Ok(Some(p.apply(g)?))
}
/// Takes the list of mods out of the save. CK3 drops what the mods added when it loads it.
pub fn forget_mods(s: &State, r: &mut Report) -> Result<Option<State>> {
    let Some(meta) = s.locate("meta_data")? else {
        return Ok(None);
    };
    let Some(list) = re!(r"\n\tmods=\{[^{}]*\}").find(meta.text(&s.g)) else {
        return Ok(None);
    };
    r.edited = re!(r#""[^"]*""#).find_iter(list.as_bytes()).count() as u32;
    let mut p = Edits::default();
    p.replace(meta.open + list.start(), meta.open + list.end(), "");
    Ok(Some(p.apply(&s.g)?))
}
