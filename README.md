# CK3 Continuum

This app converts old Crusader Kings III saves so you can play them in newer versions of the game. Your original save is not changed.

![The app](docs/workspace.png)

## Get it

1. Go to [Releases](https://github.com/skonester/CK3-Continuum/releases/latest).
2. Download the `.exe`.
3. Double-click it. There's nothing to install.

If Windows says "Windows protected your PC", click **More info**, then **Run anyway**.

## Move a 1.20 save to 1.21

You need CK3 1.21 installed. Your saves are in `Documents\Paradox Interactive\Crusader Kings III\save games`.

**First half**

1. Open the app and click **Open campaign save**. Pick your old save.
2. Click **Add reference save**. Pick `Petty_King_Murchad_of_Munster_1_21_2.ck3` from the [reference-saves](reference-saves) folder here.
3. Click **Migration plan** on the left, then **Prepare save for 1.21**. Put the new save in your `save games` folder.

**In the game**

4. Load that new save in CK3 1.21.
5. **Don't unpause.** Save the game under a new name and quit.

**Second half**

6. Back in the app, click **Overview**, then **Open campaign save**. Pick the save you just made in the game. If you closed the app, add the reference save again too.
7. Go to **Migration plan** and click **Add the 1.20 save from step 1**. Pick the one the app made in the first half.
8. Click **Repair save**. Put it in your `save games` folder.

Load that one and play.

## My save is older than 1.20

Saves from 1.16.1 and up can get to 1.21, but not in one go. You run the save through the app once for each row, starting at your version. Use the save the app made as the campaign save for the next row.

| Your save | Becomes | Reference save to use |
| --- | --- | --- |
| 1.16.1 to 1.18 | 1.19 | `Petty_King_Murchad_of_Munster_1.19.0.6.ck3` from the [reference-saves](reference-saves) folder |
| 1.19.0.6 | 1.20 | Not included. Start a new game in CK3 1.20.0.3 and save it |
| 1.20 | 1.21 | `Petty_King_Murchad_of_Munster_1_21_2.ck3` from the [reference-saves](reference-saves) folder |

For the first two rows, open your save, add the reference save, then click **Migration plan** and **Convert save**. For the last row, follow the 1.20 to 1.21 steps above.

## What's the reference-saves folder?

Save files the app can use as an example. A reference save is just a brand new game in the new version. The app looks at it to see what a healthy save should look like, then fixes yours to match. It doesn't replace your campaign.

- **The two `Petty_King_Murchad` files** are the ones you want. Click one, then click the download button.
- **The two `DonorSave` files** are old 1.20 campaigns for testing. You can ignore them.

## Good to know

- **Keep your old save.** This is still experimental and some campaigns won't make it.
- Ironman saves don't work.
- Some old buildings don't exist in 1.21, so those are gone.
- A few titles might end up with somebody else.
- Something broken? [Tell us here](https://github.com/skonester/CK3-Continuum/issues).

Free for noncommercial use ([license](LICENSE)). The 1.21 part is based on [ck3-save-updater](https://github.com/djdarcy/ck3-save-updater) by Dustin Darcy. Not made by Paradox.
