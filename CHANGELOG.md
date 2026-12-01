# Changelog

## [3.4.1] - 2026-12-02
Three changes that come straight from a user's feedback. Credits: ideas and suggestions by **[u/Falkoren](https://www.reddit.com/user/Falkoren/)** on Reddit (r/recomps). Thank you!
- **"Mark all as seen" now asks first.** It shows how many projects it will clear and waits for a Yes; nothing is asked when there is nothing to clear.
- **The large cover can be switched off.** *Settings > Show the large cover when the mouse rests on a project* (on by default).
- **Save README and release info.** Right-click one or more projects > *Save README and release info*: a folder named as in your list is made in a `notes` folder next to `projects.json`, with a copy of the project's `README.md` (GitHub projects) and a `RELEASE.txt` with the latest release, its date and its download page. Nothing else is downloaded: the app still never fetches or installs a release for you. The folder opens when done.

## [3.4.0] - 2026-11-27
- **Grid view.** A button at the bottom right (next to the language flag) switches between the list and a grid of covers. Each tile shows the cover (a card in the colour of the system when there is none), then the name, the release with an *Update* pill when there is news, and the author. Click, Ctrl / Shift click, arrow keys, Enter, F2, Delete, Ctrl+A and the right-click menu work as in the list; Ctrl + mouse wheel makes the tiles bigger or smaller. The choice is remembered.
- **Covers, chosen by you.** Right-click a project > *Set cover...* and pick a PNG or JPEG on your PC; it is shrunk to 256 px, saved as a small JPEG in a `covers` folder next to `projects.json`, and shown large when the mouse rests on the project's row (*Remove cover* undoes it). Nothing is bundled or downloaded for this. A project without a cover shows a card with its name and system, in the colour of the system.
- **Find covers online.** Right-click one or more projects > *Find covers online*. The covers come from the public [Libretro thumbnail archive](https://github.com/libretro-thumbnails), by system (taken from the name, like `(PS1)`, or from the category). For one project you choose among the versions found (USA, Europe, Japan ...); for several (Ctrl+A for all) only sure matches are taken, in the region order USA, World, Europe, Japan, and a cover you already have is never replaced. Downloaded on your PC only when you ask, and kept in `covers`.
- **SteamGridDB as a second source (optional).** Paste your own free API key in *Settings* and *Find covers online* also looks up what Libretro does not have, modern games above all (no system needed in the name). An exact name match is taken; with one project you choose among the games found. The key is sent to steamgriddb.com only, stored in `projects.json` in plain text and never exported.
- **Tells you when a new version of the app is out.** Once a day at most, when the app starts, it looks at the latest release of this repository (the free public feed, no account and no quota) and, if it is newer than yours, says so once per version and offers to open the download page. It never downloads or replaces anything by itself. Turn it off in *Settings > Tell me when a new version is out*; switching it on again checks at the next start.
- **Two new languages: Português (Brasil) and Français**, with their flags in the language menu (Windows set to Portuguese or French starts in them). The translations are new and have not been reviewed by native speakers yet: corrections are welcome.
- **Small pictures next to the projects (optional, off by default).** *Settings > Show a small picture next to each project*. The picture is the avatar of the project's owner on GitHub, or the one the server states on GitLab, Codeberg, Gitea and Forgejo. Pictures are downloaded by your own copy of the app, a few at a time in the background, and kept in a `thumbs` folder next to `projects.json`; nothing is bundled with the app. A project without one shows an empty rounded square.
- The picture's address must stay on the project's own site, a download is capped at 1.5 MB, a file that cannot be read as PNG or JPEG is dropped, and the cache files are checked before use.

## [3.3.0] - 2026-11-26
- **Languages: English, Italiano, Español.** The app starts in the language of Windows (English for any other) and remembers a choice. A small drop-down at the bottom right shows only the flag in use; click it for the three flags and switch at once, with no restart. Every text is translated: buttons, menus, messages, dialogs, status and network errors. A test checks that no text can ship without its Italian and Spanish version.
- **New button "Mark all as seen"** (in the list's own toolbar): clears the badge of every project with an update, in every tab. "Mark as seen" still works on the selection.
- **"Update available" pill:** the text is now white on a stronger glow, readable at a glance.
- Export and Import are icon-only buttons with a tooltip, to leave room for the new button and the longer Italian and Spanish labels.
- Fix: the Neon theme chosen by hand is now remembered (only Light and Dark were).
- Fix: the window, taskbar and About icon came out as the generic Windows icon after the code cleanup (the icon is resource 1, and a cleanup had turned that number into another one).

## [3.2.1] - 2026-11-26
- **Cleanup:** code tidied with clippy (about 70 small fixes: needless copies, redundant casts, simpler conditions); no change in behaviour.
- **Faster update checks:** projects are now checked by up to 6 workers at once instead of one after the other. Results keep the order of the list, and a rate limit still stops the whole check.

## [3.2.0] - 2026-11-26
- **Neon is now the default theme** on first start (a theme you already chose is kept).
- **Tabs in brand colours** (Neon). The name of a system tab takes its maker's colour, and the selected tab outlines itself in it: PlayStation indigo-blue, Sega azure, Xbox green, Nintendo red, Arcade orange, Apple (iOS, macOS) light grey, Android lime, DOS / Windows / PC / Linux amber. Other categories keep cyan-magenta. This replaces the small ring icons.
- **Project count on every tab**: a small quiet square with the number of projects in the category (the total on *All*), next to the red update badge.
- **Faster drawing**: the glowing shapes are computed once and reused instead of on every repaint, so scrolling the tabs and the list is smoother.

## [3.1.2] - 2026-11-26
- **Scroll arrows on the tab strip.** When the tabs do not all fit, a round arrow appears at each end (dimmed when there is nothing more in that direction); a click scrolls by about three tabs. The mouse wheel and selecting a tab still scroll too. Works in every theme.
- **Softer Neon tabs:** fully rounded tops; the selected tab has a thin cyan-to-magenta outline and a soft glow.

## [3.1.1] - 2026-11-26
- **Neon theme, more readable** (after the first real screenshot):
  - taller, airier rows (34 px) with a slightly larger font, and every other row a shade lighter;
  - colours by column: the release in cyan, repository, date and last check in a quiet blue-grey;
  - **Update available** is now a short glowing pill, with the versions after it in quiet text instead of inside the pill;
  - **Up to date** has a green dot;
  - the list is a rounded panel with a thin border;
  - the category box is painted like the address box (rounded, cyan when active, with a chevron);
  - tabs of game systems get a small ring mark in the maker's colour (PlayStation blue, Xbox green, Nintendo red); *All* has a small grid.

## [3.1.0] - 2026-11-25
- **Neon theme.** A third theme next to Light and Dark: deep blue-black with cyan and magenta light. The button with the moon/bolt/sun icon (bottom right) now goes round Light -> Dark -> Neon -> Light, and the choice is remembered.
  - Buttons, the address box, the tabs and the header are drawn with smooth edges. *Check for updates* and *Search* have a glowing border, *Add project* is a magenta-to-violet gradient, the address box lights up in cyan while you type, the selected tab has a glowing cyan-to-magenta underline and a soft wash.
  - The list: the selected row gets a bar of light on the left; a project with news gets a glowing dot, a bold name and its status in a glowing pill; the column titles are small capitals over a line of light. Column lines are left out for a calmer look.
  - On Windows 11 the title bar and the window border take the theme's colours too.
- The red badges on the tabs are now smooth in every theme.

## [3.0.0] - 2026-11-24
- **New name: KZ Release Tracker.** The app now has its own identity: window title, About window, file properties of the `.exe` (`KZReleaseTracker.exe`), the name it gives to servers (`KZReleaseTracker/3.0.0`), the export file name (`kz_release_tracker_<date>.json`) and the Windows application id. A new icon with the KZ monogram.
- **Credits in the About window.** It names the author of the apps this one is built on, santosasarno-code, with links to their profile, to *GitHub Release Tracker (Rust edition)* and to the original *Python / tkinter* app, and states the MIT License with both copyrights. `LICENSE` and the README carry the same notices.
- **Nothing is lost.** `projects.json` next to the `.exe` is read as before. If the list was kept in `%APPDATA%\GitHubReleaseTracker` (read-only exe folder), it is copied to `%APPDATA%\KZReleaseTracker` the first time.
- Version information of the `.exe` (it still said 2.0.0) now follows the real version.

## [2.5.0] - 2026-11-24
- **Update badges on the tabs.** A tab whose projects have releases you have not marked as seen shows a small red badge with the number, like the badges of iOS and Android app icons ("99+" beyond 99). *All* shows the total. The badges follow the data: they change after *Check for updates*, *Mark as seen*, adding, removing or moving projects. They are part of the tab strip, which appears once there is at least one category.

## [2.4.0] - 2026-11-23
- **Search** (new toolbar button): type a few words in the repository box (for example `nier recomp`) and press *Search*. The public search of **GitHub** and **GitLab** is queried and the results appear as a menu under the button, with stars, the date of the last activity and the description. Choosing one runs the usual *Add project* with its address, so the category box and the name taken from the README apply as always. If one site does not answer, the other one's results are still shown and the problem is listed at the bottom. GitHub's search has a low limit without a token (10 searches a minute); the token in Settings raises it. Only the words you typed are sent.

## [2.3.0] - 2026-11-23
- **Sort by system** (new toolbar button): files every project that has no category yet under the system written in its name, in parentheses: `Gran Turismo 7 (PS4)` goes to the category *PS4*, `Mario Kart World (NS2)` to *NS2*. It shows the categories it would create, with the number of projects in each, and asks before doing anything. Projects that already have a category are never touched, and anything can still be changed afterwards with right-click > Category. Parentheses that are not a system (`(ALT)`, `(ReGPU)`, `(2019)`) are skipped; a system must be written in capitals (or be a known name such as `WiiU` or `iOS`).

## [2.2.1] - 2026-11-23
- Right-click a project > Category > **New category...** asks for a name, creates the category (and its tab) and files the selected projects under it, so a category no longer has to exist before you can use it.

## [2.2.0] - 2026-11-23
- **Categories.** The new drop-down next to *Add project* files a project under a category: pick one you used before or type a new name (blank = no category). Every category gets its own **tab** above the list (plus *All*); a category stays available even when it is empty. Tabs scroll with the mouse wheel when there are many. Right-click a tab to delete the category (its projects stay in the list, uncategorised). Right-click a project > **Category** moves it, including several at once. With a tab selected, the box suggests that category for the next project.
- **Better names.** When a GitHub project is added, its README (and the repository description) is read and the name shown is the project's real name: the README title, or the words an abbreviation stands for (repository `MKW` whose text says "Mario Kart World" shows as *Mario Kart World*). The repository name stays in the Repository column and **Reset name** brings it back. Other hosts use the description only. If there is no README, or GitHub's rate limit is reached, the repository name is used as before.
- `projects.json` gains an optional `category` per project and a `categories` list in the settings; files that use no category are unchanged. Older versions ignore the new keys and drop them when saving.

## [2.1.0] - 2026-11-22
- Track projects on other hosts: **GitLab** (gitlab.com or your own server, with groups and subgroups), **Codeberg**, **Gitea**, **Forgejo** and self-hosted servers of those. Paste the project URL like a GitHub one; `owner/repo` still means GitHub.
- Public repositories only, no token, and only official releases: a project with just tags (or no release yet) is refused when you add it. The optional GitHub token is sent to `github.com` only.
- Projects from other hosts show the host in the Repository column. Their release links only open on the project's own host. Older versions (Rust 2.0.0, Python 1.2.x and earlier) skip these projects when reading `projects.json` and lose them when saving, so update every copy you share the file with. GitHub-only files are unchanged.
- HTTPS and plain `http://` (only when typed so) through WinHTTP; a server certificate Windows does not trust is refused with a clear message.
- Security: names such as `..` are no longer accepted in an owner or repository name.
- The About text and the token label say that other hosts are supported and that the token is for github.com only.

## [2.0.0] - 2026-11-19
- Complete rewrite of [github-release-tracker](https://github.com/santosasarno-code/github-release-tracker) (Python / tkinter) in Rust with a native Win32 interface (no Python, no tkinter). Same features as the Python v1.1.1, same `projects.json` format.
- A single small `.exe` that needs no runtime and no installer (the C runtime is linked in).
- Windows 11 look: rounded buttons and rounded input boxes (repo, token), Segoe icons, left-aligned bold headers with sort arrows, thin row and column lines (no column lines in the empty area below the list).
- Instant, readable row selection in both light and dark mode.
- Rename: hover a project to get a pencil button, or press F2, right-click > Rename, or double-click the **Project** name. Double-clicking any other column opens the release page.
- Light / dark mode (starts with your Windows theme): icon-only button at the bottom right, the status bar tells which mode is active. Dark title bar in dark mode.
- Mark as seen uses a checkbox icon.
- Smooth window resizing: columns scale in proportion, controls move in one batch, no leftover drawing artifacts.
- HTTPS through Windows' own WinHTTP: uses the Windows certificate store and your proxy settings.
- Per-monitor DPI awareness: crisp text and icons on high-DPI screens.
- Differences from the Python version: Windows 10 or 11 only; the vertical scrollbar appears only when the list is longer than the window; the right-click menus and file dialogs use the native Windows look.
