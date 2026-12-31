# CK3 Continuum: notes for the next agent

Read this before changing anything. It records what was built, what went wrong, and what the save format taught us.
Written 2026-12-16 at version 0.6.1. Check the code before relying on a detail here.

## The project

A Windows desktop app that converts old Crusader Kings III saves to newer game versions. Electron 44, Svelte 5 (runes)
and a Rust addon (napi-rs). It is one person's hobby project.

**Working rules from the owner**

- Commit on `main`. No branches, no PRs.
- Every push to `main` runs `.github/workflows/windows.yml`, which **publishes a GitHub release** named after the
  version in `package.json`. Ask before pushing. Bump the version first if the current one is already released; the
  workflow overwrites the old exe otherwise. The version is in `package.json` twice (`version` and the
  `release-x.y.z` output folder) and in `package-lock.json` twice.
- Keep replies short and plain. Say what works, what doesn't and what is untested.
- Do what was asked. Don't rewrite working code in another language or change the scope (see "Mistakes" below).
- Don't write to the owner's CK3 save folder. Read from it, and work on copies.

## How a conversion runs

| From | Step | Code |
| --- | --- | --- |
| 1.16–1.18 | to 1.19.0.6 | `native/src/conversion.rs`, `world.rs` |
| 1.19.0.6 | missing land first, then to 1.20.0.3 | `electron/land.cjs`, `world.rs`, `native/src/conversion/upgrade.rs` |
| 1.20 | to 1.21, in two steps | below |

1.20 to 1.21 needs the game in the middle, because CK3 does part of the conversion itself:

1. **Prepare** (`prepare-1.20-to-1.21`). Writes `<name>_prepared_for_1.21.ck3`. `electron/titles.cjs` first runs the
   bundled Python (`updater/titles.py`), then the Rust rules run on its result.
2. **The player** loads that save in CK3 1.21 and saves again without unpausing.
3. **Repair** (`repair-1.21`). Takes the save CK3 wrote, with the prepared save as the record of what was there before.
   Writes `<name>_converted_to_1.21.ck3`.

The Rust rules are listed in order in `run()` in `native/src/conversion/update/mod.rs`. Each one reports what it edited
and what it left, and that goes in the `.conversion.json` beside the save. An update that adds a
compatibility error reports it.

| Rules | What they do | Where |
| --- | --- | --- |
| R54, R50, R56 | Dead titles, new duchies and counties, county capitals | Python, `updater/` |
| R19, `mods` | Faces (DNA), removing the save's mod list | `faces.rs`, `genes.rs`, `gene_tables.rs` |
| R53, R33–R37, R41, R42, R44–R46, R48 | Innovations, wonders, roads, districts, buildings, holdings | `carry.rs` |
| R38–R40, R47, R51, R52, R55 | Title types, cooldowns, province sizes, missing cultures, claims | `repair.rs` |
| `cultures`, `faiths`, `baronies`, `blanks` | Our own rules, not from ck3-save-updater | `lookups.rs` |

Both steps need CK3 1.21 installed (the rules read its `game/common` files) and an untouched new game saved in 1.21 as a
reference. One is in `reference-saves/`.

The earlier steps need a reference from their exact target version, also in `reference-saves/`. **Keep the 1.20.0.3 one:**
Steam no longer offers that version (issue #1), so it can't be made again. It is dated 1066.9.17, two days into the game,
and `isReference` in `electron/saves.cjs` allows that date for 1.20.0.3 only.

**Warn, don't refuse.** The owner's rule: players want to get into the game, even if some things are wrong. A record that
can't be converted stays as it was, goes in `problems`, and the save is still written (`Problems::attempt` in
`conversion.rs`; a failed 1.21 rule is skipped). The app shows the list. Only refuse when no usable save can be written:
wrong version, unreadable or changed file, missing CK3 folder, different in-game days.

## ck3-save-updater

The `R` rules come from [ck3-save-updater](https://github.com/djdarcy/ck3-save-updater) 0.6.202 by Dustin Darcy, under
PolyForm Noncommercial plus a grant-back. Keep the licences and notices. Most rules were ported to Rust. The three title
rules run as the original Python, on a Python 3.11.9 that `npm run python` downloads to `updater/python` (gitignored,
checksum pinned in `scripts/fetch-python.mjs`). Players install nothing.

Our changes to it are marked `Continuum` in the source and listed in `updater/README.md`. If a title rule fails on an
unusual save, `titles.py` undoes it, reports "Skipped", and the conversion carries on.

## What the save format taught us

These took real work to find. Most give no error message at all.

- **`culture_manager/template_cultures` is positional.** Slot N must hold the culture for the Nth definition in the game's
  culture files, read in filename order. 1.21 inserted 11 cultures in the middle (255, up from 244), so most scripts asking
  for a culture got a different one. The log only showed the few whose slot was past the end of the list (Scottish, slot
  244, onwards). The comments in the Python (`transplant.py`, `lint.py`) say the list is not positional. They are wrong:
  their reference save lists 0, 1, 2…, which hides it. **Check this again whenever a patch adds cultures.**
- **`faith:<key>` and `rite:<key>` appear to be found by `tag`**, not by `faith_type` or `rite_type`. Evidence: a rite with
  `rite_type=armenian_rite` and `tag="armenian_apostolic"` was "not found".
- **1.20 regrouped faiths.** Ash'ari, Maturidi and others became rites of `sunni`, and so on. In a campaign that began
  earlier each is still its own faith, and the game leaves its `faith_type` blank. We fill in the type, and the largest
  faith of each type also gets the key as its tag. **We deliberately don't merge faiths or move followers.** No old faith
  matches `christian_faith`, so Insular Christianity stands in for it (or the Mozarabic Church if that is larger).
- **Title types follow the key's prefix** (`x_nf_12` is a noble family). The rule is in the game's `common/title_types`.
- **A name the game doesn't know is written back as `""`** (or `invalid=""`) the next time it saves, with no repair.
  Searching a save for `=""` is a fast way to find what was lost.
- **DNA is stored by gene position**, so any change in the gene files shifts faces. Faces must be remapped from the gene
  files the save was made with, including its mods', to the ones it will be loaded with.
- **Liege loops freeze CK3.** A custom title (`x_script_…`) can sit above an empire. Never make a title its own liege,
  directly or through others. `titles.py` checks for this and undoes the rule.
- **The Python rules find fields by their tabs.** Our Rust steps up to 1.20 write records without them, so 4,023 titles in one
  campaign were invisible and 32 were added twice (CK3 logs "Duplicate landed title name"). `tidy` in `updater/titles.py`
  indents the save first. CK3's own saves never need it.
- **Never copy people from the reference save.** It starts in 1066 and the campaign can be centuries later.
- **A faith founded during play has its parent's `faith_type` in 1.19**, and a tag like `dynamic_faith_141`. It is not a
  duplicate. In 1.20 such a rite has no type. The original is the one whose tag equals its type.
- **Not every 1.19 save has the whole map.** The owner's modded ones lack 1,935 counties. CK3 puts missing land back when it
  loads the save. A neighbouring ruler gets it, and what has no neighbour goes to the holder of the first county in the
  save: England held 1,884 counties. So `plan_world`, which gives the land 1.19 added to new rulers in a 1.16–1.18 save,
  also runs on 1.19.0.6 and 1.20 saves (`restore-land`, from `electron/land.cjs`, before the first step). There the empty
  kingdoms and provinces are still in the save and get filled in. A save with the whole map is not changed, and one from a
  different map (AGOT, Elder Kings) is left alone. **Any new starting version needs this too.**
- **CK3 1.20 lists some of the dead twice** in `dead_unprunable`. It isn't corruption.
- **Loading the wrong file ruins faces quietly.** The owner once loaded `_updated_to_1.20.0.3` instead of
  `_prepared_for_1.21`. CK3 logged "Unexpected DNA string length" and replaced every face. The app didn't notice.
- Ids carry a generation in the high byte. Use `State::next_index` for new ones.

## Checking a converted save with CK3's log

This found most of the list above. Start here when the owner says something looks wrong.

1. The log is `Documents/Paradox Interactive/Crusader Kings III/logs/error.log`. It covers one run of the game and is
   overwritten on the next. Check its time against the save's, and that `dlc_load.json` lists no mods. Files starting
   `1444_` belong to another project.
2. Group the lines before reading them: strip the timestamps, replace digits with `N`, then `sort | uniq -c | sort -rn`.
3. `near line: N` is line N of the **gamestate** in the loaded save, not of a game file. A `.ck3` here is a text header
   followed by a ZIP; unzip from the first `PK\x03\x04` and read the `gamestate` entry.
4. Compare the same record in four places: the original, the prepared save, the one CK3 wrote, and the 1.21 reference.
   That shows who lost it. The 62 blank faiths were already blank in the original.
5. If the 1.21 reference has the value, the game expects it. Work out the rule from the game's files rather than guess.

Lines that are known and harmless: old Iberian struggle history, the "Steal Artifact" scheme, one missing trait icon.

## Building and testing

```
npm run python          # once: the Python for the title rules
npm run native:build    # after any Rust change; needs the MSVC toolchain
npm test                # native and app tests
npm run test:desktop    # drives the real app
npm run package         # the portable exe, in release-x.y.z/
npm run test:portable
```

- `npm test` uses the last built addon. Rebuild first or you test old code.
- `cargo fmt` reformats files you didn't touch. Put those back.
- Tests use tiny made-up saves. They don't show that a real campaign converts, so also run a real one: copy
  `reference-saves/DonorSave1-1.20.1.1.ck3` and call `prepare` from `electron/titles.cjs` (about 70 seconds) or
  `updateSave` from `native/index.cjs` for the repair (about 20). Then look for liege loops and for `=""`.
- For scale, that campaign in 0.6.1: 27,792 faces, about 1,700 title edits, known compatibility errors 37 → 15, no loops.
- **Only loading the result in CK3 proves it works.** Agents have not done that; the owner does. Say so when you report.

## Where things stand

- 0.5.0: new step-by-step interface. 0.6.0: faces, the Python title rules, mod stripping (on by default).
  0.6.1: cultures, faiths, title types, baronies and leftovers.
- The owner loaded a 0.6.0 save in CK3 and it worked, with about 97,000 script errors in the log. 0.6.1 was written to fix
  those and passes every test, but **no log from a 0.6.1 save had been checked when this was written. Do that next.**

**Known gaps**

- Modded saves from 1.19 or older can still get wrong faces.
- Land given back to a save with a smaller map has not been loaded in CK3 yet. Its rulers are all feudal, as in 1.16 saves.
- Total conversion mods are not supported or tested. Neither is a smaller map from 1.20.1 or later: the 1.20 test saves were
  the owner's 1.19.0.6 ones, updated to 1.20.0.3.
- Land isn't restored in a save that was already prepared or finished. Convert the original again.
- Some 1.20 buildings have no place in 1.21 and are dropped. The report lists them.
- Two counts in the test campaign end up as barons, because 1.21 redraws their counties and someone else's claim wins.
- The 1.21 cultures are added without people or land, in the state a 1066 game gives them.
- If a save still lists cultures from a mod, the culture order is left alone, because the game's order isn't known.
- The `cultures` and `faiths` rules run only in the repair, so CK3 loads the prepared save without them.
- `native/README.md` links to `docs/migration-1.20.md` and `docs/compatibility.md`, which no longer exist.

## Mistakes not to repeat

- **Porting for its own sake.** The face rule was left out of an early Rust port, and converted rulers came out with
  different faces. Later, time went into porting the title rules to Rust when the owner only wanted them to work. The fix
  was to ship the Python. If tested code exists, use it.
- **Trusting our own checker.** The app's compatibility check reported 15 known problems while the game logged 97,000
  errors. The game's log is the authority.
- **Saying "it works" from tests alone.** Separate what was tested from what was loaded in CK3.
