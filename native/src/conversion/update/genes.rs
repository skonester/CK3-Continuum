//! The game's face genes, and how a face in one gene layout becomes a face in another.
//! Ported from ck3-save-updater's dna.py, copyright (c) 2026 Dustin Darcy.
//!
//! A face is `dna="<base64>"`: four bytes per gene, in the order `common/genes` defines them. Bytes
//! 0 and 2 are the dominant and recessive template, 1 and 3 their values. The game rejects a string
//! written in another layout and makes up a new face, so genes and templates are carried by name.
use super::gene_tables::{TABLES, TAIL, Table};
use crate::conversion::{Result, fail};
use base64::{
    Engine,
    engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig},
};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::LazyLock,
};

/// A gene the source lacks: template 0, the middle value.
const DEFAULT_PLACE: [u8; 4] = [0, 128, 0, 128];
/// Genes renamed between portrait-mod builds.
const RENAMES: [(&str, &str); 1] = [("gene_bs_head_round_shape", "gene_bs_head_shape")];
/// Genes folded into another: (old gene, the gene it joined, old template, new template, value scale).
/// Carried only where the gene it joined is at weight 0.
const MERGES: [(&str, &str, &str, &str, f64); 1] = [(
    "gene_bs_eye_fold_2",
    "gene_bs_eye_fold_shape",
    "eye_fold_2",
    "eye_fold_shape_neg_02",
    1.0 / 0.95,
)];
/// The gene the layout before `TAIL`'s genes ends with.
const TAIL_FOLLOWS: &str = "gene_eyebrow_inner_width";
const BASE64: GeneralPurpose = GeneralPurpose::new(
    &base64::alphabet::STANDARD,
    GeneralPurposeConfig::new()
        .with_decode_allow_trailing_bits(true)
        .with_decode_padding_mode(DecodePaddingMode::Indifferent),
);

enum Value {
    Text(String),
    Block(Body),
}
type Body = Vec<(Option<String>, Value)>;

fn tokens(text: &str) -> Vec<String> {
    static COMMENT: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"#[^\n]*").unwrap());
    static TOKEN: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r#""[^"]*"|[{}=]|[^\s{}="]+"#).unwrap());
    let text = COMMENT.replace_all(text, "");
    TOKEN
        .find_iter(&text)
        .map(|m| m.as_str().to_owned())
        .collect()
}
fn parse(tok: &[String], mut i: usize) -> (Body, usize) {
    let mut out = Vec::new();
    while i < tok.len() {
        let t = &tok[i];
        if t == "}" {
            return (out, i + 1);
        }
        if tok.get(i + 1).is_some_and(|n| n == "=") {
            let value = tok.get(i + 2).map_or("", String::as_str);
            if value == "{" {
                let (block, next) = parse(tok, i + 3);
                out.push((Some(t.clone()), Value::Block(block)));
                i = next;
            } else {
                out.push((Some(t.clone()), Value::Text(value.to_owned())));
                i += 3;
            }
        } else if t == "{" {
            let (block, next) = parse(tok, i + 1);
            out.push((None, Value::Block(block)));
            i = next;
        } else {
            out.push((None, Value::Text(t.clone())));
            i += 1;
        }
    }
    (out, i)
}

/// Where genes are read from: a game or mod folder, or a built-in table.
#[derive(Clone)]
pub enum Folder {
    Disk(PathBuf),
    Table(&'static Table),
}
impl Folder {
    fn genes(dir: &Path) -> PathBuf {
        if dir.file_name().is_some_and(|n| n == "genes") {
            dir.to_owned()
        } else {
            dir.join("common/genes")
        }
    }
    pub fn has_genes(dir: &Path) -> bool {
        fs::read_dir(Self::genes(dir)).is_ok_and(|files| {
            files
                .flatten()
                .any(|f| f.path().extension().is_some_and(|e| e == "txt"))
        })
    }
    fn files(&self) -> Result<Vec<(String, String)>> {
        let dir = match self {
            Self::Table(t) => {
                return Ok(t
                    .files
                    .iter()
                    .map(|(name, text)| ((*name).to_owned(), (*text).to_owned()))
                    .collect());
            }
            Self::Disk(dir) => Self::genes(dir),
        };
        let mut out = Vec::new();
        let Ok(files) = fs::read_dir(dir) else {
            return Ok(out);
        };
        for file in files.flatten().map(|f| f.path()) {
            if file.extension().is_some_and(|e| e == "txt") {
                let raw = fs::read(&file).map_err(fail)?;
                let text = String::from_utf8_lossy(&raw);
                let name = file.file_name().unwrap().to_string_lossy().into_owned();
                out.push((name, text.trim_start_matches('\u{feff}').to_owned()));
            }
        }
        Ok(out)
    }
}

pub struct Gene {
    pub name: String,
    color: bool,
    /// Not stored in a face.
    special: bool,
    /// Template name and index, in the order declared.
    templates: Vec<(String, u32)>,
    /// The game or mod it came from.
    pub src: String,
    file: String,
    order: usize,
}
impl Gene {
    fn index(&self, template: &str) -> Option<u32> {
        self.templates.iter().find(|t| t.0 == template).map(|t| t.1)
    }
}
fn templates(gene: &Body) -> Vec<(String, u32)> {
    let mut out: Vec<(String, u32)> = Vec::new();
    for (name, value) in gene {
        let (Some(name), Value::Block(body)) = (name, value) else {
            continue;
        };
        for (key, value) in body {
            let (Some("index"), Value::Text(text)) = (key.as_deref(), value) else {
                continue;
            };
            if let Some(index) = super::text::number(text.as_bytes()) {
                match out.iter_mut().find(|t| t.0 == *name) {
                    Some(known) => known.1 = index,
                    None => out.push((name.clone(), index)),
                }
            }
        }
    }
    out
}
fn add_genes(
    genes: &mut Vec<Gene>,
    category: &str,
    special: bool,
    body: &Body,
    src: &str,
    file: &str,
) {
    if !matches!(category, "color_genes" | "morph_genes" | "accessory_genes") {
        return;
    }
    for (name, value) in body {
        if let (Some(name), Value::Block(gene)) = (name, value) {
            genes.retain(|g| g.name != *name);
            let order = genes.len();
            genes.push(Gene {
                name: name.clone(),
                color: category == "color_genes",
                special,
                templates: templates(gene),
                src: src.to_owned(),
                file: file.to_owned(),
                order,
            });
        }
    }
}
/// Every gene the folders define: a later file of the same name replaces the earlier file whole, and
/// a later gene of the same name replaces the earlier gene.
pub fn load_genes(spec: &[(String, Folder)]) -> Result<Vec<Gene>> {
    let mut files: BTreeMap<String, (&str, String)> = BTreeMap::new();
    for (label, folder) in spec {
        for (name, text) in folder.files()? {
            files.insert(name, (label, text));
        }
    }
    let mut genes = Vec::new();
    for (file, (src, text)) in &files {
        for (key, value) in &parse(&tokens(text), 0).0 {
            let (Some(key), Value::Block(body)) = (key, value) else {
                continue;
            };
            if key == "special_genes" {
                for (key, value) in body {
                    if let (Some(key), Value::Block(body)) = (key, value) {
                        add_genes(&mut genes, key, true, body, src, file);
                    }
                }
            } else {
                add_genes(&mut genes, key, false, body, src, file);
            }
        }
    }
    Ok(genes)
}

/// The genes stored in a face, in the order their bytes are.
pub struct Layout {
    pub spec: Vec<(String, Folder)>,
    pub genes: Vec<Gene>,
}
impl Layout {
    pub fn new(spec: Vec<(String, Folder)>) -> Result<Self> {
        let mut genes = load_genes(&spec)?;
        genes.retain(|g| !g.special);
        genes.sort_by(|a, b| a.file.cmp(&b.file).then(a.order.cmp(&b.order)));
        Ok(Self { spec, genes })
    }
    /// The base64 length of a face in this layout.
    fn length(&self) -> usize {
        (4 * self.genes.len()).div_ceil(3) * 4
    }
    fn place(&self, gene: &str) -> Option<usize> {
        self.genes.iter().position(|g| g.name == gene)
    }
    pub fn has(&self, gene: &str) -> bool {
        self.place(gene).is_some()
    }
    /// Whether the gene, or what it became, is in this layout.
    pub fn carries(&self, gene: &str) -> bool {
        self.has(gene)
            || RENAMES.iter().any(|r| r.0 == gene && self.has(r.1))
            || MERGES.iter().any(|m| m.0 == gene && self.has(m.1))
    }
}

/// Python's `difflib.SequenceMatcher(None, a, b).ratio()`.
fn ratio(a: &[char], b: &[char]) -> f64 {
    fn matched(a: &[char], b: &[char]) -> usize {
        let (mut best_a, mut best_b, mut size) = (0, 0, 0);
        let mut previous = vec![0usize; b.len() + 1];
        for (i, x) in a.iter().enumerate() {
            let mut row = vec![0usize; b.len() + 1];
            for (j, y) in b.iter().enumerate() {
                if x == y {
                    let k = previous[j] + 1;
                    row[j + 1] = k;
                    if k > size {
                        (best_a, best_b, size) = (i + 1 - k, j + 1 - k, k);
                    }
                }
            }
            previous = row;
        }
        if size == 0 {
            return 0;
        }
        size + matched(&a[..best_a], &b[..best_b])
            + matched(&a[best_a + size..], &b[best_b + size..])
    }
    let total = a.len() + b.len();
    if total == 0 {
        return 1.0;
    }
    2.0 * matched(a, b) as f64 / total as f64
}
/// Where a template the target lacks goes: the closest name, but never to one that draws nothing.
fn closest_template<'a>(lost: &str, target: &'a [(String, u32)]) -> Option<&'a (String, u32)> {
    let draws = !lost.starts_with("no_");
    let word: Vec<char> = lost.chars().collect();
    let near = target
        .iter()
        .filter(|t| !(draws && t.0.starts_with("no_")))
        .map(|t| (ratio(&t.0.chars().collect::<Vec<_>>(), &word), t))
        .filter(|(score, _)| *score >= 0.6)
        .max_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.0.cmp(&b.1.0)));
    if let Some((_, template)) = near {
        return Some(template);
    }
    let mut by_index: Vec<_> = target.iter().collect();
    by_index.sort_by_key(|t| t.1);
    if draws && by_index.first().is_some_and(|t| t.0.starts_with("no_")) {
        return by_index.into_iter().find(|t| !t.0.starts_with("no_"));
    }
    None
}

enum Move {
    Default,
    Copy(usize),
    /// The source place, what each template byte becomes, and the highest template it defines.
    Map(usize, Box<[u8; 256]>, Option<u32>),
}
struct Merge {
    place: usize,
    source: usize,
    from: u32,
    to: u8,
    scale: f64,
}
/// How faces in one layout become faces in another.
pub struct Plan {
    places: usize,
    source_length: usize,
    target_length: usize,
    moves: Vec<Move>,
    merges: Vec<Merge>,
    identity: bool,
}
fn byte(index: u32) -> u8 {
    u8::try_from(index).unwrap_or(0)
}
impl Plan {
    pub fn new(source: &Layout, target: &Layout) -> Self {
        let mut moves = Vec::new();
        let mut same = source.genes.len() == target.genes.len();
        let mut used = HashSet::new();
        for (place, gene) in target.genes.iter().enumerate() {
            let renamed = || {
                let (old, _) = RENAMES
                    .iter()
                    .find(|(old, new)| *new == gene.name && !target.has(old))?;
                source.place(old)
            };
            let Some(from) = source.place(&gene.name).or_else(renamed) else {
                same = false;
                moves.push(Move::Default);
                continue;
            };
            used.insert(from);
            same &= from == place;
            if gene.color {
                moves.push(Move::Copy(from));
                continue;
            }
            let old = &source.genes[from];
            let mut mapped = HashMap::new();
            for (name, index) in &old.templates {
                let to = gene
                    .index(name)
                    .or_else(|| closest_template(name, &gene.templates).map(|t| t.1));
                if let Some(to) = to {
                    mapped.insert(*index, to);
                }
            }
            same &= mapped.len() == old.templates.len() && mapped.iter().all(|(a, b)| a == b);
            let mut map = Box::new([0u8; 256]);
            for (from, to) in mapped {
                if let Some(slot) = map.get_mut(from as usize) {
                    *slot = byte(to);
                }
            }
            let top = old.templates.iter().map(|t| t.1).max();
            moves.push(Move::Map(from, map, top));
        }
        let mut merges = Vec::new();
        for (old, into, from, to, scale) in MERGES {
            if target.has(old) || !source.has(into) {
                continue;
            }
            let (Some(origin), Some(place)) = (source.place(old), target.place(into)) else {
                continue;
            };
            if let (Some(from), Some(to)) = (
                source.genes[origin].index(from),
                target.genes[place].index(to),
            ) {
                used.insert(origin);
                merges.push(Merge {
                    place,
                    source: origin,
                    from,
                    to: byte(to),
                    scale,
                });
            }
        }
        Self {
            places: source.genes.len(),
            source_length: source.length(),
            target_length: target.length(),
            identity: same && used.len() == source.genes.len(),
            moves,
            merges,
        }
    }
    fn apply(&self, face: &[u8], fit: &mut Fit) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.moves.len() * 4);
        for step in &self.moves {
            let old = match step {
                Move::Default => None,
                Move::Copy(from) | Move::Map(from, ..) => face.get(from * 4..from * 4 + 4),
            };
            match (old, step) {
                (None, _) => out.extend_from_slice(&DEFAULT_PLACE),
                (Some(b), Move::Map(_, map, top)) => {
                    if let Some(top) = top {
                        fit.undefined +=
                            u64::from(u32::from(b[0]) > *top) + u64::from(u32::from(b[2]) > *top);
                    }
                    out.extend_from_slice(&[map[b[0] as usize], b[1], map[b[2] as usize], b[3]]);
                }
                (Some(b), _) => out.extend_from_slice(b),
            }
            fit.read += if matches!(step, Move::Map(..)) { 2 } else { 0 };
        }
        for m in &self.merges {
            let Some(b) = face.get(m.source * 4..m.source * 4 + 4) else {
                continue;
            };
            for k in [0, 2] {
                let into = m.place * 4 + k;
                if u32::from(b[k]) == m.from && b[k + 1] != 0 && out[into + 1] == 0 {
                    out[into] = m.to;
                    out[into + 1] =
                        (f64::from(b[k + 1]) * m.scale).round_ties_even().min(255.0) as u8;
                }
            }
        }
        out
    }
    /// The face in the target layout, and how many genes past the source layout were dropped. The
    /// length only checks the layout; it never decides it.
    pub fn translate(&self, s: &[u8], fit: &mut Fit) -> (Outcome, usize) {
        if s.len() == self.target_length && s.len() != self.source_length {
            return (Outcome::Same, 0);
        }
        if s.len() < self.source_length {
            return (Outcome::Shorter, 0);
        }
        let Ok(raw) = BASE64.decode(s) else {
            return (Outcome::Unreadable, 0);
        };
        let extra = if s.len() == self.source_length {
            0
        } else {
            (raw.len() / 4).saturating_sub(self.places)
        };
        let applied = self.apply(&raw[..raw.len().min(4 * self.places)], fit);
        if self.identity && extra == 0 {
            return (Outcome::Same, 0);
        }
        let new = BASE64.encode(applied).into_bytes();
        if new == s {
            (Outcome::Same, extra)
        } else {
            (Outcome::Translated(new), extra)
        }
    }
}
/// How well faces fit the layout they were read in.
#[derive(Default)]
pub struct Fit {
    /// Template bytes past the last template their gene defines.
    pub undefined: u64,
    pub read: u64,
}
#[derive(PartialEq, Debug)]
pub enum Outcome {
    Same,
    Translated(Vec<u8>),
    Shorter,
    Unreadable,
}

/// The plan for faces that hold the genes a later build appended, by their length, where those genes
/// fit the source layout.
pub fn tail_plan(source: &Layout, target: &Layout) -> Result<Option<(usize, Plan)>> {
    if source.genes.last().is_none_or(|g| g.name != TAIL_FOLLOWS) {
        return Ok(None);
    }
    let table = TABLES.iter().find(|t| t.folder == TAIL).unwrap();
    let mut spec = source.spec.clone();
    spec.push((table.name.to_owned(), Folder::Table(table)));
    let longer = Layout::new(spec)?;
    let before = source.genes.len();
    let fits = longer.genes.len() > before
        && std::iter::zip(&longer.genes, &source.genes).all(|(a, b)| a.name == b.name)
        && longer.genes[before..].iter().all(|g| !source.has(&g.name));
    Ok(fits.then(|| (longer.length(), Plan::new(&longer, target))))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn layout(text: &'static str) -> Layout {
        let table = Box::leak(Box::new(Table {
            folder: "test",
            name: "test",
            game_lines: &[],
            stands_in: &[],
            files: Box::leak(Box::new([("a.txt", text)])),
        }));
        Layout::new(vec![("test".into(), Folder::Table(table))]).unwrap()
    }
    #[test]
    fn carries_genes_and_templates_by_name() {
        let source = layout(
            "color_genes={ hair={} } morph_genes={ nose={ small={index=0} big={index=1} } modded={ a={index=0} } } special_genes={ accessory_genes={ hats={ x={index=0} } } }",
        );
        let target = layout(
            "morph_genes={ nose={ big={index=0} small={index=1} } fresh={ a={index=0} } } color_genes={ hair={} }",
        );
        assert_eq!(source.genes.len(), 3);
        let plan = Plan::new(&source, &target);
        let mut fit = Fit::default();
        let face = [1, 2, 3, 4, 1, 73, 0, 152, 0, 9, 0, 9];
        assert_eq!(
            plan.apply(&face, &mut fit),
            [0, 73, 1, 152, 0, 128, 0, 128, 1, 2, 3, 4]
        );
        assert_eq!((fit.undefined, fit.read), (0, 2));
        assert_eq!(plan.translate(b"AAAA", &mut fit).0, Outcome::Shorter);
    }
    #[test]
    fn similar_names_score_as_pythons_difflib_does() {
        let score = |a: &str, b: &str| {
            ratio(
                &a.chars().collect::<Vec<_>>(),
                &b.chars().collect::<Vec<_>>(),
            )
        };
        assert_eq!(score("abcd", "bcde"), 0.75);
        assert_eq!(score("", ""), 1.0);
        let pool = [("no_eyes".to_owned(), 0), ("plain".to_owned(), 1)];
        assert_eq!(closest_template("eyes_old", &pool).unwrap().1, 1);
    }
    #[test]
    fn built_in_tables_fit_together() {
        let table = |folder: &str| {
            let t = TABLES.iter().find(|t| t.folder == folder).unwrap();
            (t.name.to_owned(), Folder::Table(t))
        };
        let vanilla = Layout::new(vec![table("vanilla_1.8.2")]).unwrap();
        assert_eq!(vanilla.genes.len(), 104);
        let epe = Layout::new(vec![table("vanilla_1.8.2"), table("epe_1.6.0")]).unwrap();
        assert_eq!(epe.genes.len(), 130);
        let (length, plan) = tail_plan(&epe, &epe).unwrap().unwrap();
        assert_eq!((length, plan.places), (712, 133));
    }
}
