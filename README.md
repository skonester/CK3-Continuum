# CK3 Continuum

This app converts old Crusader Kings III saves so you can play them in newer versions of the game. Your original save is not changed.

![The app](docs/workspace.png)

## Get it

1. Go to [Releases](https://github.com/skonester/CK3-Continuum/releases/latest).
2. Download the `.exe`.
3. Double-click it. There's nothing to install.

If Windows says "Windows protected your PC", click **More info**, then **Run anyway**.

## Convert a save

You need CK3 1.21 installed.

1. Open the app. It lists the saves in your CK3 save folder. Pick yours and click **Convert**.
2. When the app says it's your turn, load the prepared save in CK3. **Don't unpause.** Save the game under a new name.
3. Go back to the app. It finds the save you just made. Click **Finish the conversion**.

Load the save that ends in `_converted_to_1.21` and play.

You can close the app at any point. Your campaign waits under **Pick up where you left off**.

## Which saves work

| Your save | What happens |
| --- | --- |
| 1.20 | Works as above |
| 1.19.0.6 | The app also needs a new game saved in CK3 1.20.0.3, and tells you when |
| 1.16 to 1.18 | Goes to 1.19 first, then the same as 1.19.0.6 |

Saves from before 1.16 and Ironman saves don't work.

## Good to know

- **Keep your old save.** This is still experimental and some campaigns won't make it.
- If a save won't load, open it in the app and click **Save details and troubleshooting**.
- Some old buildings don't exist in 1.21, so those are gone.
- A few titles might end up with somebody else.
- Something broken? [Tell us here](https://github.com/skonester/CK3-Continuum/issues).

Free for noncommercial use ([license](LICENSE)). The 1.21 part is based on [ck3-save-updater](https://github.com/djdarcy/ck3-save-updater) by Dustin Darcy. Not made by Paradox.
