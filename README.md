# OpenDocky

**English** | [Italiano](README.it.md)

An open-source configurator for the **Ajazz AKP03E** (6 LCD keys, 3 round buttons, 3 knobs), built to
replace the vendor software. Windows only.

**[Get it from the Microsoft Store](https://apps.microsoft.com/detail/9NC0S27Z2CBF)** or
[download the installer](https://github.com/TheCorpsDev/opendocky/releases/latest). It is free either way: see
[Installation](#installation).

The interface is available in **English** and **Italian**: it follows the Windows language, and you can
change it in Device › Language.

![The main window: the device in the middle, the action catalogue on the right, and a menu that opens right on the key](docs/img/configure.png)

*The screenshots show a real setup, without a device plugged in. Personal data is removed and the plug readings are
example values.*

## Why

The device is nice, the software that comes with it is heavy and limited. OpenDocky is a small native
app that does the same things (and some more), keeps your settings in readable files on your PC and
needs no account. No telemetry: the only thing it does online by itself is ask GitHub whether there is a new
version, and you can turn that off (the Microsoft Store version never does it). Details
are in the [privacy policy](PRIVACY.md).

## What it does

### Set up by looking at the device

At the first launch a short guide lights up one part of the window at a time; skip it with Esc, and replay
it from Device › Information.

The window mirrors the device in real time: pages, folders, presses and knob turns. Changes are applied
and saved immediately, with undo and redo. The pencil at the top right turns editing on: while it is off a click
presses the key, while it is on (a label above the device says so) it opens the key's menu. Drag actions onto keys, reorder pages and profiles, swap keys,
drop a key on another page's thumbnail (or on + for a new page, where it takes the first place; rest on a thumbnail to open that page and
swap with the key you choose), drop a key on a folder to put it inside (to swap the two, drag the folder), search everything with
Ctrl+K.

### Actions

Open apps, files and folders; websites (also in a new window); keyboard shortcuts; type or paste text;
passwords encrypted with your Windows account; media keys; mouse clicks and scrolling; window controls;
sounds with volume, output and repeat; mute, microphone and audio output switching; brightness; pages,
folders and profiles; clock, page indicator, a timer (a countdown or a Pomodoro, with an optional sound at the end), PC status (processor, memory, disk or network), web requests and address status (green or red, checked every 30 seconds). A green dot can show on an "Open app" key while the app is running. The catalogue is a column on the right that starts collapsed;
rest on a card to read what it does. Each category has its own logo.

![The action catalogue](docs/img/actions.png)

A key can also show **what is playing** (Spotify, the browser, video players): the cover as background with title
and artist, or the cover alone. Pressing it pauses and resumes.

Each LCD key and round button can have a different action on tap, double tap and long press.

### Make it yours

Title and its position, any colour, built-in icons or your own image (an app's logo is picked up
automatically when you choose the app).

![Appearance of a key: title, colour, image and icons](docs/img/appearance.png)

One picture can also be split across the six keys, or you can paint them all with a single colour, from
Device › Appearance.

![A single wallpaper across the six keys](docs/img/wallpaper.png)

### Knobs that do real work

Master volume, **per-app volume** (with an on-screen popup), display brightness, page scrolling, or any
action for a turn to the left and one to the right.

![Settings of a knob controlling the volume of an app](docs/img/knobs.png)

### Flows and switches

Chain several actions with pauses in one key, or make a key that alternates between two actions and two
looks.

![A flow with four steps](docs/img/flow.png)

### Folders, pages and profiles

Folders hold more keys, on one or more pages: inside a folder the thumbnails at the bottom are its own pages, and the
"Previous page" and "Next page" keys turn them. Drag a key onto a folder to put it in, and onto "Leave the folder" to
take it out. Profiles can switch automatically when an app comes to the foreground.

![Inside a folder](docs/img/folder.png)

Spotify, Discord, Orbital, Claude Code, Tapo and the Windows settings are **plugins**: the Plugin section turns them on and off and holds
their settings. When a plugin is off its actions leave the catalogue and its keys stay, marked as off. They are
built into the app, so there is nothing to download.

**Discord** has three keys, mute, deafen and camera. Mute and deafen press Discord's own shortcuts
(Ctrl+Shift+M and Ctrl+Shift+D) unless you choose others; the camera has none, so add one in Discord
(Keybinds) and enter the same one in the plugin. The keys do not show whether you are muted.

Keys can also show **counts from Orbital** (a personal GitHub dashboard): open pull requests, failing
checks, Dependabot updates or tasks, each with its own card. It needs your Orbital address and a read-only key.

**Tapo** keys turn your smart plugs on and off and show their state (and, for the plugs that measure it,
the watts). The plugin asks for your TP-Link account: the password is stored encrypted on the PC and OpenDocky
talks to the plugs directly on your home network, without going through the cloud. It drives single plugs
(P100, P105, P110, P115, P125, TP10), not power strips. A Tapo key can wear one of seventeen colour drawings of
what the plug feeds: a lamp, a fan, a coffee machine and so on.

![Two Tapo keys, on with their watts, and the drawings to pick from](docs/img/tapo.png)

**Spotify** has its own keys: shuffle (off, on, Smart Shuffle, like Spotify's own button) and repeat, like the current song, jump
15 seconds back or forward (also on a knob), jump to your playlists, and open a playlist from its share link
(the key takes its name and cover from Spotify, no login needed). Liking briefly brings
Spotify to the front to press its own shortcut.

A key can also show your **Claude Code sessions**: how many are working and how many are waiting for you.
See [Claude Code](#claude-code) to connect it.

### Device settings

Brightness, what to show when the displays are off, turning them off when the PC is locked, start with
Windows, updates, and export/import of your profiles (passwords can be left out or protected).

An optional **screensaver** (off by default) starts after a few minutes without touching the device: a clock
across the six keys, an image, or dark displays. The first touch only closes it.

![The device page](docs/img/device.png)

## Installation

You need a 64-bit (x64) PC with **Windows 11** or **Windows 10** (version 22H2 recommended). On Windows 10
OpenDocky 1.6.0 has been tested in a 22H2 virtual machine, without the device connected: if something does not work
there, please [open an issue](https://github.com/TheCorpsDev/opendocky/issues).

Before starting OpenDocky close the Ajazz software (and OpenDeck, if you use it): only one program at a
time can talk to the device.

The program is the same in both versions: pick one, because only one copy can run at a time.

### Microsoft Store (Windows 10 and 11)

Install it from the [Microsoft Store](https://apps.microsoft.com/detail/9NC0S27Z2CBF). There is no SmartScreen warning,
and the Store keeps it up to date. On Windows 10 it needs version 2004 or newer; if Microsoft's WebView2 is missing, at
the first launch OpenDocky offers to install it.

If you already use the installer version, quit it from its icon near the clock before opening the Store one. At its
first launch the Store version copies your profiles, images and settings; then you can uninstall the other. Profile
backups are not copied: they stay in `%APPDATA%\OpenDocky`.

Your settings live in `%LOCALAPPDATA%\Packages\TheCorpsDev.OpenDocky_h0tmv61796kgw\LocalState\OpenDocky`. Windows
deletes them if you uninstall the app, so export your profiles first if you want to keep them.

### Installer (Windows 10 and 11)

Download the installer (the `.exe` file) from the
[latest release](https://github.com/TheCorpsDev/opendocky/releases/latest) and run it. It installs for your user
only, no administrator rights needed. The installer is not signed by a certificate authority, so the
browser may block the download (in Edge, choose "Keep" from the menu next to the file) and Windows may show a
SmartScreen warning. The window relies on Microsoft's WebView2, already part of Windows 11; if it is missing, the
installer downloads it, so stay connected to the internet.

The installed app looks for a new version when it starts and once an hour, tells you with a Windows
notification, and installs it when you press "Install". You can turn this off in the Updates page.
Updates are verified against the project's signing key before they run.

Your settings live in `%APPDATA%\OpenDocky`.

### Build it yourself

You need [Rust](https://rustup.rs) (MSVC toolchain), the Visual Studio C++ Build Tools,
[Node.js](https://nodejs.org) 22 or newer and WebView2 (already part of Windows 11).

```powershell
git clone https://github.com/TheCorpsDev/opendocky.git
cd opendocky\app
npm ci
npx tauri build
```

You will find `opendocky-app.exe` in `target\release` and the installer in `target\release\bundle\nsis`.

## Claude Code

The **Claude sessions** key relies on a small script,
[opendocky-claude.sh](integrations/claude-code/opendocky-claude.sh), called by Claude Code hooks when a session
is working, waiting or closed. It writes one file per session into the `claude` folder of OpenDocky's data,
containing **only the state**: no messages or paths, and nothing is sent over the network.

1. Download the script and keep it wherever you like.
2. Add these lines to `~/.claude/settings.json`, replacing `$SCRIPT` with the script's path and `$FOLDER` with
   the folder shown in Plugin › Claude Code, usually `C:/Users/YOU/AppData/Roaming/OpenDocky/claude` (from WSL,
   `/mnt/c/Users/YOU/AppData/Roaming/OpenDocky/claude`). The Microsoft Store version uses a different folder, so
   copy the one it shows.
   If you already have hooks, merge them with yours.

```json
{
  "hooks": {
    "UserPromptSubmit": [{ "hooks": [{ "type": "command", "command": "sh '$SCRIPT' working '$FOLDER'", "timeout": 5 }] }],
    "PostToolUse": [{ "matcher": "*", "hooks": [{ "type": "command", "command": "sh '$SCRIPT' working '$FOLDER'", "timeout": 5 }] }],
    "PreToolUse": [{ "matcher": "AskUserQuestion|ExitPlanMode", "hooks": [{ "type": "command", "command": "sh '$SCRIPT' waiting '$FOLDER'", "timeout": 5 }] }],
    "PermissionRequest": [{ "matcher": "*", "hooks": [{ "type": "command", "command": "sh '$SCRIPT' waiting '$FOLDER'", "timeout": 5 }] }],
    "Stop": [{ "hooks": [{ "type": "command", "command": "sh '$SCRIPT' waiting '$FOLDER'", "timeout": 5 }] }],
    "StopFailure": [{ "hooks": [{ "type": "command", "command": "sh '$SCRIPT' waiting '$FOLDER'", "timeout": 5 }] }],
    "SessionEnd": [{ "hooks": [{ "type": "command", "command": "sh '$SCRIPT' end '$FOLDER'", "timeout": 5 }] }]
  }
}
```

"Waiting" means Claude has finished or is asking for something; after 30 minutes it no longer counts.
Interrupting Claude sends no signal, so that session shows as working for up to 15 more minutes.

## Coming next

- More live information on the keys (server status)
- Ready-made actions for more apps (browsers, VS Code)
- Third-party plugins, later

## Development

Rust + [Tauri 2](https://tauri.app) + React. The documentation is in Italian.

| Path | Content |
|---|---|
| `crates/core` | model, storage, navigation, gestures, key rendering (no device needed) |
| `crates/device`, `crates/engine` | talking to the AKP03E |
| `crates/actions`, `crates/apps` | what the keys do on Windows, installed apps and their icons |
| `app/` | the window: React + TypeScript and Tauri |
| `crates/app` | the same engine without a window |
| `docs/` | specification, architecture, data format, device notes, decisions |
| `opendocky.html` | the original interactive design prototype |

[GitHub Actions](.github/workflows/test.yml) runs the tests of the engine and of the interface on every pull request.
To run them yourself:

```sh
cargo test -p opendocky-core -p opendocky-apps -p opendocky-actions
```

```sh
cd app && npm test
```

`app/src-tauri` accepts `--senza-dispositivo` (don't touch the device) and `--dati <folder>` (use another
data folder), handy to try changes next to the installed app. On Windows, `node app/e2e/smoke.mjs <exe>`
drives the built app end to end, and `node app/e2e/screenshots.mjs <exe> docs/img` takes a set of pictures
of it with the example profiles.

## Credits

- [mirajazz](https://github.com/4ndv/mirajazz) (MPL-2.0), the device protocol
- [Phosphor Icons](https://phosphoricons.com) (MIT), see `assets/phosphor/LICENSE`
- [Simple Icons](https://simpleicons.org) (CC0) for the Spotify, Discord and Claude logos, which belong to
  their owners
- [tapo](https://github.com/mihai-dinculescu/tapo) (MIT), an unofficial library for TP-Link's Tapo devices; the
  Tapo name and logo belong to TP-Link
- [Tauri](https://tauri.app) and [resvg](https://github.com/linebender/resvg)

Related: [ajazz-mixer](https://github.com/TheCorpsDev/ajazz-mixer) and
[opendeck-mixer](https://github.com/TheCorpsDev/opendeck-mixer), volume plugins for other software.

## License

[MIT](LICENSE). OpenDocky is an independent project, not affiliated with or endorsed by Ajazz or Mirabox.
Product names and trademarks belong to their owners.
