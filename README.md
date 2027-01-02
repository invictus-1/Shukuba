![Shukuba 宿場: Kaidō, a file manager, and Noren, a Start menu for Windows](docs/banner.png)

# 宿場 Shukuba

**Two free programs for 64-bit Windows 10 and 11 that take over from Explorer and the Start menu, and give both back whenever you like.**

| | |
|---|---|
| **街道 Kaidō** | A file manager. Opens folders at once, deletes and puts back in a moment, finds every file on every drive while you type. |
| **暖簾 Noren** | A Start menu, and a taskbar if you want one. On the screen at once, also when the PC is busy, and finds programs, settings and files while you type. |

A *shukuba* (宿場) was a post town: the place on the old highways of Japan where travellers found a bed, fresh horses and a meal. *Kaidō* (街道) is the highway, *Noren* (暖簾) the cloth over the door. Both are part of the free 生活 (Seikatsu) Suite. Each works without the other.

## Kaidō

![A folder with photos in Kaidō, in the theme Momiji](docs/kaido-pictures.png)

- **Its own bin.** Deleting a folder with thousands of files takes a moment, and Ctrl + Z brings it back. The bin never empties by itself.
- **Search.** Every name on all drives, USB sticks too, as you type, without administrator rights.
- **Two folders side by side**, each with its own tabs. F9.
- **Many new names at once**, all of them shown before anything happens. One Ctrl + Z takes them back.
- **One box for everything.** Ctrl + P, then a word: a command, a setting or a folder.
- **What takes up the space**, as a map. A whole drive in seconds, if you allow it to read the drive's table. The next time it also shows what grew.
- **Files that are there twice.** It compares them byte by byte and only shows them. Nothing goes into the bin unless you put it there.
- **Copies that are checked.** To another drive, Hikyaku's engine copies and reads everything back. Only then does a move take the originals away and free their space. A copy never touches them.
- **Windows' own menu** is the last line of Kaidō's, for whatever other programs put there.
- **Both together:** while Noren runs, the right mouse button on a program in Kaidō pins it to Noren's menu or its taskbar.
- **A preview** beside the list or with the space bar, eight views, pictures of videos.
- **Details of everything:** a small box when the mouse rests on a file, more beside the list, all of it in Properties: camera and date of photos, length and codec of videos, artist and album of music, author and pages of documents, maker and signature of programs, what is in an archive or a folder, and checksums that are compared with the one you copied.
- **Eight themes**, each with an accent colour of your choice, soft transparency, and seven languages: English, German, Spanish, Russian, Chinese, Japanese and Korean.

| Two folders side by side | Many new names at once |
|---|---|
| ![Two folders side by side](docs/kaido-two-sides.png) | ![Every new name is shown before anything changes](docs/kaido-names.png) |
| **One box for everything** | **What takes up the space** |
| ![The box with commands and settings](docs/kaido-box.png) | ![A map of a folder's files by size, in the theme Snow](docs/kaido-space.png) |

### In Explorer's place

Only if you switch it on, under Settings, With Windows. Then folders, drives, Win + E and "Show in folder" of other programs open in Kaidō. No file of Windows is changed and nothing is loaded into other programs. If Kaidō ever fails to open three times in two minutes, it gives everything back to Explorer by itself. **Back to Windows.cmd** does it without Kaidō, and so does removing it.

What stays Windows' own: the desktop, the taskbar, and the "Save as" windows of other programs. A bar under those can take you to a folder that is open in Kaidō.

### Where it holds back

Kaidō deletes what it can bring back. Drives without NTFS, as most USB sticks and SD cards are, can't have its bin: there it asks every time, says that it can't be undone, and only then deletes. Cut and paste from such a drive to another removes each original once its copy is checked, and that can't be undone either. In network folders it shows, opens and copies, but doesn't delete. What Windows itself keeps in the root of a drive, `Windows` or `Program Files` for example, stays as it is. A folder whose files lie only in a cloud has to be downloaded before it can be deleted or moved out of there.

## Noren

![Noren's menu in the look Curtain: pinned programs, files opened last, folders](docs/noren-curtain.png)

- **Fast, above all.** The menu waits ready-made in memory: about 40 thousandths of a second from the Windows key to the screen. It is a program of its own, so it opens even while Explorer hangs.
- **Type to find** programs, Windows' settings and files on all NTFS drives. Sums too: `200 + 15%`.
- **The right mouse button on everything:** as administrator, open with, copy, delete, send to, properties, and what other programs offer, all in Noren's own menu. It knows an installed program from a file that just lies there. Other apps of the suite show up where they fit, if you have them: Shimatsu uninstalls, Zakki edits, Shoko packs, Saihai says what is locking a file.
- **Five looks:** a curtain, a wide hall, the classic one with two columns, and two after the menus of Windows 7 and Windows 10. Pinned programs can be put into groups.
- **See-through** in ten steps, or not at all. Words stay readable at every step.
- **Eight themes,** a picture of your own behind the menu, small movements that never make you wait, and the same seven languages as Kaidō.
- **For the keyboard and for screen readers** as much as for the mouse.

| Type to find | The right mouse button |
|---|---|
| ![Programs, settings and files that begin with har](docs/noren-search.png) | ![The menu of a program, with uninstalling and properties](docs/noren-right-click.png) |

![The look Hall, with pinned programs in groups](docs/noren-hall.png)

| Retro 7 | Retro 10 |
|---|---|
| ![A list of pinned programs beside the folders, on dark glass](docs/noren-retro-7.png) | ![All apps by their letters, beside square tiles](docs/noren-retro-10.png) |

### A taskbar of its own

![Noren's taskbar, with thin lines under the programs that run](docs/noren-taskbar.png)

Off at first, one switch in the settings. Then Noren's taskbar lies in the place of Windows' own, on every screen.

- **Programs in one row,** pinned or running, with previews of their windows. Drag them into the order you like.
- **The right mouse button** shows what a program offers itself, such as "New window" or the pages you visit often, and Noren's own lines below.
- **The signs beside the clock** in a box that you sort by dragging, sound with the mouse wheel, network, the language you type in, and a clock with seconds if you like.
- **Its look:** cloths that come down over the program in front, as see-through as you want, with an accent colour of your choice.
- **What plays now,** with its title: a click stops it and goes on. Can be switched off.
- **The weather,** off at first. It needs a place that you type in, and asks open-meteo.com for it every half hour. Nothing else is sent.
- **The battery** of a laptop, and a red number on programs that write how many messages are new into their title.
- **By keyboard:** Windows + T goes to the programs, Windows + B to the signs beside the clock, and a screen reader reads them out.
- It steps aside for films and games in full screen.

If it ever fails three times in two minutes, or as soon as you switch it off, Windows' own taskbar is back. Only if every part of Noren is ended by hand at the same moment, in Task Manager for example, nobody is left to bring it back: then start Noren again, or run **Back to Windows.cmd**.

Quick settings, notifications and the calendar are still Windows' own.

### In the Start menu's place

Noren answers the Windows key and lays its own sign over the Start button. Both can be switched off, each by itself. No file of Windows is changed and nothing is loaded into Explorer. Windows' own menu is always there with Ctrl + Esc, and while a program with administrator rights is in front, the Windows key opens it too. If Noren fails three times in two minutes, it leaves the key to Windows, and **Back to Windows.cmd** does that at any time. It starts with Windows only if you tick that; then it comes right after you sign in, before the other programs.

## Installing

![Kaidō's setup, with a courier under the moon](docs/kaido-setup.png)

Take `Kaido-Setup-….exe` or `Noren-Setup-….exe` from the [newest release](https://github.com/invictus-1/Shukuba/releases/latest). They need 64-bit Windows 11, or Windows 10 from version 1703. So far they were tested on Windows 11 only. Both are only for your own account and need no administrator; if you let Noren start with Windows, Windows may ask for one once. Removing works like with every program, under Windows' settings. Kaidō leaves its bin where it is and tells you.

The setups aren't signed for Windows, so SmartScreen may warn you the first time. Every setup has a `.sig` beside it, made with the suite's key; the programs check it before they offer an update.

## Privacy

Nothing is counted, sent or collected. The programs go online for two things only. They ask GitHub whether there is a newer version, on a click or once a day while you use them. You can switch the daily look off. And if you switch on the weather in Noren's taskbar, it asks open-meteo.com for the place you typed in, every half hour; it is off at first. The problem log stays on your PC, and names of your files never get into it.

## Building it

Rust, and Hikyaku's source in a folder `飛脚` beside this one: Kaidō uses its engine for copying. Then `pwsh -File build.ps1` in `kaido`, which puts the setup into `kaido/dist`, and `pwsh -File build.ps1 -Release` in `noren`, which needs nothing else.

## Licence

GPL-3.0-only. The fonts in it are under the SIL Open Font License.
