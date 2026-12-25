<div align="center">

<img src="assets/logo.png" alt="KZ Release Tracker" width="128" height="128">

# KZ Release Tracker

**Follow the latest release of the projects you care about. One small portable `.exe`, no account, no token.**

[![Latest release](https://img.shields.io/github/v/release/kingpinzero/kz-release-tracker?style=flat-square&color=19f0ff&labelColor=0b1020)](https://github.com/kingpinzero/kz-release-tracker/releases/latest)
[![Build](https://img.shields.io/github/actions/workflow/status/kingpinzero/kz-release-tracker/ci.yml?style=flat-square&labelColor=0b1020&label=build)](https://github.com/kingpinzero/kz-release-tracker/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-ff3ddb?style=flat-square&labelColor=0b1020)](LICENSE)
![Windows 10 / 11](https://img.shields.io/badge/Windows-10%20%7C%2011-19f0ff?style=flat-square&labelColor=0b1020)
![Rust](https://img.shields.io/badge/made%20with-Rust-ff3ddb?style=flat-square&labelColor=0b1020)

**English** · [Italiano](README.it.md) · [Español](README.es.md)

<br>

<img src="docs/screenshot.png" alt="KZ Release Tracker, Neon theme" width="860">

</div>

<br>

KZ Release Tracker is a small Windows app that tracks the latest release of projects on **GitHub, GitLab, Codeberg, Gitea / Forgejo** and self-hosted servers, and tells you when a new one appears. It is made for people who follow many projects at once (recompilation and port projects, emulators, tools) and want one list with what is new.

It only **reads** release information. It never downloads or installs anything.

<p align="center"><a href="https://www.paypal.com/donate?business=9AU7V4X7P2UEN&no_recurring=0&currency_code=EUR&item_name=To+support+more+projects+and+development+costs.+Anything+helps%2C+even+a+coffee%21+Thanks+from+the+bottom+of+my+heart%21"><img src="https://www.paypalobjects.com/en_US/IT/i/btn/btn_donateCC_LG.gif" alt="Donate with PayPal"></a><br>
<i>Enjoying it? Support the development of this and future projects with a donation, even just a coffee ☕ Thank you from the bottom of my heart ❤️</i></p>

## Download

Get `KZReleaseTracker.exe` from the **[latest release](https://github.com/kingpinzero/kz-release-tracker/releases/latest)** and run it. There is nothing to install. Windows 10 or 11 and an internet connection are all you need.

> The exe is not code-signed, so Windows SmartScreen may warn the first time (*More info > Run anyway*). Compare its SHA-256 with the one in the release notes if you want to be sure. You can also [build it yourself](#build-it).

## Features

- **Add a project** by pasting its URL or `owner/repo`. GitLab (also your own server, with groups and subgroups), Codeberg, Gitea and Forgejo work the same way; public repositories only, no token.
- **Update detection.** *Check for updates* refreshes every project and highlights the new ones (`Update available: v1.0 -> v1.1`). *Mark as seen* clears one project, **Mark all as seen** clears them all.
- **Categories and tabs.** File each project under a category; every category becomes a tab, with a count of its projects and a red **badge** for the ones with news, like on a phone.
- **Sort by system.** Files the projects whose name ends with a system, e.g. `Gran Turismo 7 (PS4)`, under *PS4*. It shows what it will do and asks first; categories you chose are never touched.
- **Better names.** When adding a GitHub project the README is read: the name becomes the README's title, or what an abbreviation stands for (`MKW` is *Mario Kart World*). Rename any project with the pencil, **F2** or the right-click menu.
- **Search** GitHub and GitLab by words (`nier recomp`) and add a result with one click.
- **Three themes:** Light, Dark and **Neon** (the default), with glowing edges and tabs in the colours of the console makers.
- **Five languages: English, Italiano, Español, Português (Brasil), Français.** The app starts in the language of Windows; the flag at the bottom right switches it at once.
- **Small pictures** (optional, off by default): the avatar of each project's owner next to its name, downloaded on your PC when you turn it on in *Settings* and kept in a `thumbs` folder next to `projects.json`. Nothing is bundled with the app.
- **Covers you choose:** right-click a project > *Set cover...* and pick a picture from your PC; it is shown large when the mouse rests on the project. Kept in a `covers` folder next to `projects.json`; nothing is bundled or downloaded. *Find covers online* looks them up in the public [Libretro thumbnail archive](https://github.com/libretro-thumbnails) for the system in the project's name (`(PS1)`, `(Saturn)`...) or category; without a cover the project shows a card with its name. With your own free [SteamGridDB](https://www.steamgriddb.com) API key (*Settings*) it also finds modern games. Covers belong to their owners and are downloaded by you, for your own use.
- **New-version notice:** once a day at most, at start-up, the app looks at the latest release of this repository and tells you once if a newer one is out, offering to open the download page. It never installs anything by itself; switch it off in *Settings*.
- **Keep a copy of the README:** right-click > *Save README and release info* makes a folder named as in your list (in `notes`, next to `projects.json`) with the project's `README.md` and a `RELEASE.txt` with the latest release and its download page. Nothing else is downloaded.
- **Favorites and Trash:** star the projects you care about (own tab, optionally first in the list, checked first; with the Favorites tab open the check covers only them). *Move to the Trash* keeps a project in the list without checking it; projects whose repository seems gone can be moved there in one go, after you confirm.
- **Categories your way:** rename, reorder, colour, and an icon for each tab: a small badge with the system's short name by default, a drawn shape, or a picture of your own.
- **List or grid.** A button at the bottom right switches to a grid of covers: name, release (with an *Update* pill) and author under each one.
- **Import / Export** the list as `.json` (merge or replace; the token is never exported).
- Sort by any column, per-monitor DPI, resizable columns. Portable: no installer, no registry entries. The data is `projects.json` next to the exe (or in `%APPDATA%\KZReleaseTracker` if that folder is read-only).

## Build it

You need [Rust](https://rustup.rs) (the default *MSVC* option) and **Build Tools for Visual Studio** with the workload *Desktop development with C++* (it includes the Windows SDK).

```bat
build.bat
```

The result is in `dist\`: `KZReleaseTracker.exe`, its `.sha256` and the release notes. By hand: `cargo test --lib` runs the logic tests, `cargo build --release` builds `target\release\kz-release-tracker.exe`. See [RELEASING.md](RELEASING.md) for the release steps.

## Settings and data

- The optional GitHub token (Settings) is stored in plain text in `projects.json` and never exported. Normal use does not need it: releases are read from GitHub's public feed. It is sent to `github.com` only, never to another host.
- Other hosts are read through their public API (GitLab `/api/v4/projects/<path>/releases`, Gitea / Forgejo / Codeberg `/api/v1/repos/<owner>/<repo>/releases`). Draft releases are ignored; only official releases count, not bare tags.
- Links stored in your data are only opened if they point to the project's own host. Whatever a server answers is treated as untrusted. The app never turns TLS certificate checks off.
- `projects.json` stays compatible with the apps this one comes from: lists can move between them, and they ignore what they do not know (the categories).

## Project layout

| Path | What it is |
|---|---|
| `src/lib.rs` | All logic without Windows code: parsing, release lookup, update detection, import/export, sorting. Unit-tested |
| `src/categories.rs`, `src/names.rs`, `src/search.rs` | Categories and tabs, names from the README, project search |
| `src/i18n.rs`, `src/i18n/` | Languages: English in the code, one table per other language, and a test that no text goes untranslated |
| `src/thumbs.rs` | The small pictures: where to get one, reading PNG / JPEG safely, the cache. Unit-tested |
| `src/covers.rs` | The covers: reading the picture you pick, shrinking it, the small JPEG kept on disk. Unit-tested |
| `src/libretro.rs` | Finding a game's cover in the Libretro archive: clean title, matching, regions, file lists. Unit-tested |
| `src/steamgriddb.rs` | The optional second source of covers: search by name, best box art, only SteamGridDB's own addresses. Unit-tested |
| `src/ui/grid.rs` | The grid view: tiles drawn pixel by pixel, selection and keyboard |
| `src/fx.rs` | The Neon look: rounded boxes with glow and the flags, drawn pixel by pixel |
| `src/ui.rs`, `src/dialogs.rs`, `src/http.rs` | The Win32 windows and HTTPS through WinHTTP |
| `app.rc`, `app.manifest`, `icon.ico`, `build.rs` | Icon, version info, DPI and modern-controls manifest |
| `.github/workflows/` | Tests on every push (`ci.yml`), release build on a version tag (`release.yml`), manual build (`build.yml`) |

## Adding a language

Every visible text is written once in English in the code, as `t("...")`. The other texts are the tables in `src/i18n/` (`it.rs`, `es.rs`, `pt.rs`, `fr.rs`): copy one, translate the right-hand side, add the language to `src/i18n.rs` and its flag to `src/fx.rs`. The test `every_text_is_translated` lists whatever is missing.

## Credits

KZ Release Tracker is a fork, and it exists thanks to the work of others:

- **[santosasarno-code](https://github.com/santosasarno-code)** wrote [**GitHub Release Tracker (Rust edition)**](https://github.com/santosasarno-code/github-release-tracker-rs), the app this one is based on, itself a rewrite of the original Python / tkinter app [**github-release-tracker**](https://github.com/santosasarno-code/github-release-tracker). The release lookup, the data format, the native Win32 window and the first version of most of what you see here are theirs. Thank you.
- Categories, tabs and badges, names from the README, *Sort by system*, search, the Neon theme, the languages and the rest were added by **KingpinZero**.
- Feedback that shaped 3.4.1 (confirmation on *Mark all as seen*, the cover popup switch, *Save README and release info*) came from **[u/Falkoren](https://www.reddit.com/user/Falkoren/)** on Reddit.

Built with [Rust](https://www.rust-lang.org), [serde](https://serde.rs), [serde_json](https://github.com/serde-rs/json) and [windows-sys](https://github.com/microsoft/windows-rs). Names and logos of consoles, games and companies belong to their owners; the app only uses their names as labels and their brand colours for the tabs.

## More projects by the same author

* **[SSF2T DOS Edition Remastered](https://github.com/kingpinzero/SSF2T-DOS-Edition-Remastered)**: the forgotten 1995 PC CD-ROM *Super Street Fighter II Turbo*, native on Windows
* **[Pray for Death: Dead Again](https://github.com/kingpinzero/DEADAGAIN)**: the 1996 DOS fighting game, statically recompiled for Windows and Linux
* **[Fightin' Spirit CD32 Remaster](https://github.com/kingpinzero/Fightin-Spirit-Perpetual-Craze)**: Light Shock's Italian cult fighter, native on Windows and Linux
* **[Gekido Collection](https://github.com/kingpinzero/Gekido-Collection)**: *Gekido: Urban Fighters* (PS1) and *Gekido Advance* (GBA), recompiled, with a launcher and extras
* **[TOTO: Prism Arts Rally Collection](https://github.com/kingpinzero/TOTO)**: *Rally de Africa* and *Rally de Europe* (PS1), recompiled for Windows
* **[Dogana](https://github.com/kingpinzero/Dogana)**: a tiny Windows app that checks a downloaded file before you open it, with VirusTotal and the No-Intro and Redump catalogues

## License

[MIT](LICENSE). Copyright (c) 2026 santosasarno-code; modifications copyright (c) 2026 KingpinZero. Keep both notices if you fork it.

The original project's README in Bahasa Indonesia is kept in [docs/README.id.md](docs/README.id.md) (upstream text, not updated for this app).
