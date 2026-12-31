# Title rules

`ck3_save_migrator/` is [ck3-save-updater](https://github.com/djdarcy/ck3-save-updater) 0.6.202, copyright (c) 2026
Dustin Darcy, under the PolyForm Noncommercial License 1.0.0 (`LICENSE.md`) with its `GRANT-BACK.md`.
`dazzle_lib/` is its one dependency here, with its own license.

`titles.py` runs three of its rules on a 1.20 save before the Rust rules: R54 (titles 1.21 no longer has), R50
(1.21's new duchies and counties) and R56 (county capitals). The app starts it with the Python in `python/`, which
`npm run python` downloads.

The rules find fields by CK3's indentation, which our own steps up to 1.20 don't write. `tidy` in `titles.py` indents
those saves first. Without it the rules miss titles that are there and add them a second time.

Changed here, marked `Continuum` in the source:

- Nobody is copied from the 1066 reference save. The save's own people hold the new titles.
- A new county that several counts have a claim to goes to the one the land favours. It used to stop the update.
- Several baronies can move into the same county. That used to stop the update too.
- A ruler's own title is never made his liege, and a custom title's liege is never changed. A rule that still leaves a title as its own liege is undone.
- Every new title somebody holds is dated to the day of the save.
