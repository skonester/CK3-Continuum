# CK3 Continuum

This app converts old Crusader Kings III saves so you can keep playing them in CK3 1.21. It makes new saves and leaves your original alone.

**It's made for the base game and its DLC.** Total conversion mods, like A Game of Thrones (AGOT) and Elder Kings, haven't been tested and aren't supported.

![The app](docs/workspace.png)

## Get it

1. Go to [Releases](https://github.com/skonester/CK3-Continuum/releases/latest).
2. Download the `.exe`.
3. Double-click it. There's nothing to install.

If Windows says "Windows protected your PC", click **More info**, then **Run anyway**.

## Convert a save

You need CK3 1.21 installed. You don't need an older version of CK3, unless your save is from a 1.19 patch other than 1.19.0.6.

The app does most of the work, but you have to open CK3 once in the middle.

1. **In the app:** pick your save and click **Convert**. A save from before 1.20 has more than one step, so keep clicking **Convert** until the app says **Load and save it in CK3**.
2. **In CK3:** load the save that ends in `_prepared_for_1.21`. **Don't unpause.** Save the game under a new name.
3. **Back in the app:** it finds the save you just made. Click **Finish the conversion**.
4. **Play** the save that ends in `_converted_to_1.21`.

You can close the app at any point. Your campaign waits under **Pick up where you left off**.

### Which file is which?

The new saves go in your CK3 save folder, next to your original.

| The name ends in | What to do with it |
| --- | --- |
| `_updated_to_1.19.0.6` or `_updated_to_1.20.0.3` | Nothing. It's a step along the way. **Don't load it in CK3**, or you'll lose everyone's faces. |
| `_prepared_for_1.21` | Load it once in CK3, save without unpausing, and go back to the app. Don't play this one. |
| `_converted_to_1.21` | **This is the one you play.** |

Once your campaign is running well, you can delete the others. Keep your original.

## Which saves work

To see your save's version, open it in the app.

| Your save is from | Can it be converted? |
| --- | --- |
| 1.20, any patch | **Yes.** This is the best tested. |
| 1.19.0.6 | **Yes.** The app takes it through 1.20 for you. |
| Another 1.19 patch | **Not directly.** Load it in CK3 1.19.0.6 and save it again first. |
| 1.16, 1.17 or 1.18 | **Yes, but less tested.** The app takes it through 1.19 and 1.20 for you. |
| 1.15 or older | **No** |
| Ironman, any version | **No** |

"Yes" means the app can make the new save. It can't promise that every campaign will load and play well in CK3.

## If you used mods

- **Total conversions (AGOT, Elder Kings and similar):** not supported. They have their own map, titles and characters, and this app only knows the ones in CK3 itself.
- **Smaller mods:** you can try, but expect rough edges. The app asks if you want to go on without your mods or keep them. Without them, whatever they added is gone. To keep them, turn on their 1.21 versions in the CK3 launcher before you convert.
- **Mods that made the map smaller:** the missing parts of the world come back, because 1.21 has the full map.

## What to expect in your new save

**Your campaign carries on.** Your ruler, family, realm and date stay the same.

**Some things will look different:**

- **New rulers in land your save didn't have.** Saves from 1.16 to 1.18 get the parts of the map that 1.19 added. Saves with a smaller map get the rest of the world back. This land gets new, made-up rulers, all of them feudal, even in places like China and the steppe.
- **Some counties change.** 1.21 redrew parts of the map, so a few titles may be gone or belong to somebody else.
- **Some buildings are gone,** because 1.21 doesn't have them.
- **Faces may change a little,** mostly if you used a portrait mod.

**You may see a list of things that didn't convert cleanly.** The app makes the save anyway, so you can still try it.

## If something goes wrong

- **Your original is safe.** The app never changes it, so you can always start again.
- **The app says your save is from a different in-game day.** Time moved forward in CK3. Load the `_prepared_for_1.21` save again and save before you unpause.
- **Everyone's face is wrong.** You may have loaded the wrong file. Check that it ends in `_prepared_for_1.21`.
- **One ruler suddenly owns half the world.** That save was made with an older version of this app. Get the latest one and convert your original save again.
- **The save won't load, or CK3 crashes.** [Tell us here](https://github.com/skonester/CK3-Continuum/issues). Say which version your save is from and which mods you used, and attach the original save if you can.

This is still experimental, and some campaigns won't make it.

Free for noncommercial use ([license](LICENSE)). The 1.21 part is based on [ck3-save-updater](https://github.com/djdarcy/ck3-save-updater) by Dustin Darcy. Not made by Paradox.
