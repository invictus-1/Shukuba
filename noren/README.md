# 暖簾 Noren (trial version)

A Start menu that opens with the Windows key and isn't inside Explorer. The plan: `Open work/Start menu plan.md`. These are its steps 1 and 2, made on 2026-12-25, steps 3 and 4, made on 2026-12-26, and step 5, made on 2026-12-27, with the logo, the small movements and what was noticed in daily use since then. Nothing is on GitHub.

## What it does

- **The Windows key** opens and closes it. Ctrl + Esc does what it always did. Win + E, Win + R and the rest are untouched.
- **The Start button** (`button.rs`). A small window with Noren's sign lies over Windows' own, on every taskbar, also while the previews of open windows are shown. The button underneath is untouched. Left opens Noren, right opens Windows' own list. If the menu doesn't answer, a click opens Windows' own.
- **Pinned programs.** At the first start it takes over what Start11 has pinned, in its order (only read, once). Drag to move them, the right mouse button for the rest.
- **Carried out of the menu.** Any program, pinned, in the list or found, can be dragged onto Noren's own taskbar, which makes room and pins it there, or onto the desktop, which gets a shortcut at that place. Esc takes it back. The right mouse button has "Pin to taskbar" and "Unpin from taskbar" too. The menu tells the taskbar by messages where the mouse is (`carry` in `main.rs`, `guest` in `bar.rs`).
- **The right mouse button** (`kin.rs`, `theirs.rs`). Programs: as administrator, pin, folder, uninstall with Shimatsu (Store apps: Windows' page), properties. Files and folders: open with, folder, path, and our own apps where they fit, found by what each wrote down for Explorer. "More…" shows what other programs offer, read by the helper, and from there Windows' own menu opens. `installed.rs` tells an installed program (uninstall) from a mere file (delete). That, properties and "Open with" run in a helper, `Noren.exe --theirs`, so nothing others hang into that menu can pull Noren down. It ends with its last window, and soon after the menu itself has left.
- **Typing** finds apps and Windows' settings at once, and files on all drives below them a moment later. Enter opens the first, Ctrl + 2 to 9 the others, the right mouse button shows its folder or copies its path. Files are looked for from two letters on.
- **Sums:** `1,250 * (3 + 4)`, `200 + 15%`, `sqrt(2)`. Enter copies the result. What was understood is always shown, because 1,250 can mean two things.
- **All apps.** Folders and settings on the right. Lock, sleep, sign out, restart, shut down: the last three ask, and Enter alone never does it.
- **Three looks** (`home.rs`): curtain, hall, classic. While one types, each turns into the same board. **Eight colours** (`theme.rs`), the same as Kaidō's.
- **Groups of pinned programs.** The right mouse button puts one into a new or another group, dragging does too. A click on a group's name gives it another, the right mouse button takes it apart.
- **Files opened last** (`recent.rs`): read from Windows' own folder of shortcuts, never changed, nothing of it is written down. In the classic look an arrow shows the files a program opens; in the others they stand in its right-click menu. **Which program is worked out from Windows' settings for that kind of file.** It is not the program's own list.
- **A picture of one's own behind the menu** (`wall.rs`): find a picture by typing, then the right mouse button. Noren keeps a small copy (`behind.bin`). The theme's colour lies over it, as much as the words need to stay readable.
- **See-through** ("Glass" in the settings, `theme.rs`): off, or ten steps. Windows blurs what lies behind, letters and icons stay solid. Each point carries in its upper byte how much shines through, turned round only on its way to the window (`Canvas::onto`). So that the background is right from the first picture on, the closed menu waits shown but cloaked (`wait` in `main.rs`). Not while Windows' own switch for transparency is off, nor with a picture of one's own.
- **Movement** (`motion.rs`): opening, the menu stands there at once and only rises a little, the curtain parts or the petals sway. Closing, it is gone at once, and a picture of it that takes no clicks fades for 0.11 s. A light, a little menu or a new page comes softly. Letters, the wheel and dragging never do. Nothing waits for a movement, and it keeps to Windows' own setting for animations. A switch turns all of it off.
- **The logo** (`logo.rs`, drawn by `make-icon.py`): red in the program file and on the shortcut, for good. The sign on the Start button and the one inside Noren take the theme's colours at once. 16, 20 and 24 px are drawn by hand.
- **Seven languages** (`words.rs`, `lang/*.json`): English, German, Spanish, Russian, Chinese, Japanese, Korean. It takes Windows' own unless somebody chooses one. Windows' settings are found by their name in that language and by the English one. The problem report stays English.
- **Without a mouse:** the arrows go through the pinned ones and the lists, Tab through every button, Enter or the space bar presses, the menu key opens the little menu. **A screen reader** hears all of it (`speak.rs`, `access.rs`).
- **Settings** (the wheel): looks, colours and language, a switch for the key, the button, files, files opened last, movement, one's own picture and starting with Windows, end Noren, copy the problem report.

## What it doesn't do yet

With a window of administrator rights in front, Windows' own menu opens. In whole-screen programs the key stays Windows' own.

While Windows' own menu is open, or has just closed with nothing else clicked since, Windows lets no other program to the front. Then key and button close Windows' menu, or open it. With a normal program in front before, Noren opens as always.

## The setup

`setup.rs` and `welcome.rs`: the setup is Noren itself, called `Noren Setup ….exe`. The curtain parts while it installs.

- Only for one's own account: `%LOCALAPPDATA%\Programs\Noren`, a shortcut, an entry in Windows' list of apps. No administrator, nothing is downloaded. **"Start with Windows" is off** until somebody ticks it.
- An update asks the running Noren to end, and only takes its place once the new file lies ready and is proven. If it ran before, it runs again. If it hangs, the setup says so and changes nothing.
- If Start11 or Open-Shell runs, it says that both want the same key.
- Removing leaves what is pinned and the settings, unless one ticks that they go too. Kaidō's lists of names are never touched.
- `--silent` works without a window. Exit codes: 0 done, 1 Windows refused, 2 it doesn't end, 3 a newer one is there, 4 a link in place of a folder, 5 closed without doing anything, 6 started as administrator, 7 the setup is open already.

## How it finds files

- `find.rs`: the names of all files are kept by **a run of its own, `--find`**. It starts with the second letter typed and ends by itself after 10 minutes without a question, after 30 seconds if the PC is short of memory, and at once when the menu ends. The menu asks through a pipe nobody else can see.
- `names.rs` is Kaidō's, with a few lines of our own at the end. **The kept lists are Kaidō's files** (`%LOCALAPPDATA%\Kaido\Names`): both read and write them, and both keep them fresh by Windows' journal of changes. They lie there only as long as Kaidō keeps lists itself; otherwise they lie in Noren's own folder (`%LOCALAPPDATA%\Noren\Names`).
- **These files are large, so they are written rarely:** after a drive was read, and otherwise only when the helper ends, something changed, and the file is a day old or the journal is about to drop its place. A list that isn't complete never takes the place of another. Rules agreed with Kaidō's chat on 2026-12-26. No administrator rights, no file is ever opened, nothing runs while nobody searches. Only NTFS drives, as in Kaidō.
- A list that is damaged or of another format is never used: the drive is read again.
- `pages.rs`: Windows' settings, with other words for them. A test compares each address with what this Windows knows. `sums.rs`: the sums.

## The way back

- **It changes one thing in Windows:** the entry that starts it after signing in, and only if somebody switches that on.
- The key is Noren's only while Noren runs **and its window answers**. Otherwise the same press opens Windows' own menu.
- `door.rs`: a second run of the program, the doorman, starts the menu again if it ends or hangs. After three times in two minutes both are gone. If nobody is the desktop then, it starts Explorer.
- `Back to Windows.cmd` takes all of it away with Windows' own tools.

## How it stays quick

- The menu is drawn beforehand, opening only shows it. The window's thread never touches a drive, an icon or another program.
- The key has a thread of its own (`hook.rs`). Every start has one too (`launch.rs`), and programs are started directly, not through Windows' shell.
- The list with all icons is kept in one file (`apps.bin`) and shown at once after signing in.
- `speed.txt` says for each day how often it was opened, the middle and the slowest time. Numbers only.

Where things are: `%LOCALAPPDATA%\Noren`. `NOREN_HOME` gives tests a place of their own, `NOREN_LOG` writes down moments for the speed test. With `NOREN_HOME` the lists of names lie in there too, never in Kaidō's real folder (that one is then `NOREN_HOME\Kaido`). `NOREN_DRIVES` (`CD`) and `NOREN_STAY` (seconds) are for tests of the search.

## Working on it

| | |
|---|---|
| Tests, side by side | `bash run-tests.sh [part of a name]` |
| The real program with real keys, in the throwaway Windows | `python box-test.py <new folder name> [pics calm cpu memory drive explorer ways alone button button2 search many beside broken looks moves speak setup logo motion sign cover film glass shine]`, after `cargo build --release --offline` here and in `drive` |
| Experiments, same command | `bands`, `bands2`: which window stays above the taskbar. `front`: how to come to the front. `back`, `leave`: Explorer goes and comes back (`without` or `with` before it: Noren's button off or on) |
| Why Explorer sometimes stays behind when asked to leave | `asked.<menu, list, panels, taskbar or programs>`, with `.with` at the end: beside Noren |
| What a screen reader hears, and the setup with its window | the parts `speak` and `setup`: `speak-test.ps1`, `setup-test.ps1` |
| A new text | write it in English with `tr("…")`. `words_list.rs` says which translations are missing. `NOREN_TEXTS=<file>` and the test `write_the_list` write all of them down |
| Five million made-up names, for `many` | `cargo test --release --offline many_names -- --ignored --nocapture`, with `NOREN_SHORT=1` and `NOREN_HOME` set to the folder named by `MANY` in `box-test.py` |
| Build | `pwsh -NoProfile -File build.ps1`, gives `dist/Noren-Setup-<version>.exe` without the user name in it; the tests take that build |

`gfx.rs`, `path.rs`, `names.rs`, `problems.rs`, `words.rs` and `access.rs` with their tests come from Kaidō and Zakki, `setup.rs` follows Kaidō's, `kin.rs` and `theirs.rs` follow Kaidō's `kin.rs` and `others.rs`, `disk.rs` is made of parts of Kaidō's `safe.rs` and `list.rs`. If Kaidō changes the first line of its lists (the format), take `names.rs` over again.
