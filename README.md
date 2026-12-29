# Smooth Remaster

A desktop bar for Windows 11, written in Rust: AI limits, system load, Spotify and a home panel, on top of your desktop, in place of the taskbar, or both.

[Download](https://github.com/xenogamer0/smooth-remaster/releases/latest) · [What is different](#what-is-different-from-smooth) · A fork of [Smooth](https://github.com/fursonek/smooth) by fursonek and contributors

![The Smooth Remaster bar](docs/images/remaster-bar.png)

| AI limits | Spotify | Appearance |
|---|---|---|
| ![AI limits panel](docs/images/remaster-ai.png) | ![Spotify panel](docs/images/remaster-spotify.png) | ![Appearance settings](docs/images/remaster-look.png) |

## What is different from Smooth

**Three places.** Choose under *Settings → Appearance → Place*:

- *Top of the desktop* (default): the bar stays under your windows and comes to the front while something of it is open.
- *Taskbar*: a bar at the bottom that hides the Windows taskbar on every screen that has the bar.
- *Both*: the two at once.

While the bar is at the top, *Replace the taskbar* on the *General* page adds the bottom bar.

**On the screens you choose.** Under *Settings → Appearance → Position*, pick one, two, three or all screens, or click the ones you want in the drawing of your desk. A screen without the bar keeps the Windows taskbar, which slides in when the pointer touches the edge.

**Five AI services in one island:** Claude, Codex, Antigravity, Muse and Grok. Point at the island or click it to see the limits each service reports, such as the session and the week. Muse and Grok are read with their own commands, `muse usage --json` and `grok usage --json`; their login files are not read.

**Spotify island.** Play, pause, skip and volume. With `spotify_cli.exe` from your Spotify installation, you can also save the track to Liked Songs.

**Disks and USB sticks.** The disk island shows the Windows drive. You can add other drives, and removable drives appear while connected. A click on a drive in the panel opens it.

**Appearance on one page.** Glass, colour, size, position, bar behaviour and motion are all under *Appearance*.

**No automatic updates.** The updater is turned off, so this fork never replaces itself with a release of the original.

![The bar in other colours](docs/images/remaster-colours.png)

## What stays from Smooth

The pill, the home panel, Start and search, Alt+Tab, quick settings, and a language that follows Windows. In the top place, Smooth Remaster leaves the Windows key and Alt+Tab to Windows until you turn them on under *Shortcuts*. The [original README](https://github.com/fursonek/smooth#readme) describes these parts.

## Your taskbar always comes back

The state of the taskbar is saved before it is hidden, and a second small process restores it if the program quits or crashes.
If it ever stays hidden, run `smooth-remaster.exe --restore`.

## Getting it

Download `smooth-remaster.exe` from the [latest release](https://github.com/xenogamer0/smooth-remaster/releases/latest).

```
smooth-remaster.exe --try         start without hiding the taskbar or taking keys
smooth-remaster.exe               start
smooth-remaster.exe --install     copy to your programs, with a shortcut
smooth-remaster.exe --quit        close it
smooth-remaster.exe --uninstall   remove the installed copy
```

The file is not signed, so Windows SmartScreen may warn you the first time. Settings and lists are in `%LOCALAPPDATA%\Smooth Remaster`.

To build it, install [Rust](https://rustup.rs) and the Visual Studio C++ build tools, then run `cargo build --release`. The program is in `target\release`.

## Google Calendar

What you add to the agenda goes to your main Google calendar, and the events of the calendars you have ticked there show up here. Events are checked about every five minutes, and when you open the home panel. Only events made in Smooth Remaster can be deleted from it.

Google asks every program to be registered, so you need a file of your own once:

1. In the [Google Cloud console](https://console.cloud.google.com), create a project and enable the *Google Calendar API*.
2. Set up the consent screen for yourself, and publish it: while it is in testing, Google ends the access after seven days.
3. Under *Credentials*, create an OAuth client of the type *Desktop app* and download its JSON file.
4. Save it as `%LOCALAPPDATA%\Smooth Remaster\google.json`.
5. *Settings → Weather and accounts → Calendars → Google Calendar → Connect*, and say yes in the browser.

*Disconnect* throws the key away on this PC. To take the access back at Google too, use the [connections of your account](https://myaccount.google.com/connections).

## Privacy

Smooth Remaster has no telemetry and does not ask you to create an account. It does not check for updates.

**On by default:**

- AI limits: about every five minutes it runs the installed command line programs (`claude`, `codex`, `agy`, `muse`, `grok`) and reads their answer. Those programs may contact their own services. Turn this off with *Settings → AI limits → Ask the programs themselves*.
- AI limits also come from local files written by Claude Code, the Claude app, Codex and T3 Code.
- Spotify: if `spotify_cli.exe` is there, the Spotify island uses it for the current track, Liked Songs and volume.

**Only after you set it up or use it, over HTTPS:**

- Weather: the town you type, then its coordinates, go to [Open-Meteo](https://open-meteo.com).
- GitHub activity: the public contributions page of the user name you enter.
- Calendars: the `.ics` addresses you add.
- Google Calendar: once you connect it, events go both ways between the agenda and your Google account. The key is kept encrypted by Windows in `%LOCALAPPDATA%\Smooth Remaster\google.bin`.
- Your own AI limit sources: the `https://` addresses you add.
- Web searches open in your browser with the search engine you chose.

## Known limits

- Tested on one version of Windows 11 only (build 26300), on x64.
- Plugging in a real USB stick has not been tested yet.
- The three places are recent.

## Credit and licence

Smooth is by fursonek and contributors. Smooth Remaster is a fork of it, under the [GNU GPL, version 3](LICENSE). The `motion`, `shapes` and `compose` crates are available under MIT or Apache 2.0. Weather data by [Open-Meteo](https://open-meteo.com), CC BY 4.0.

This project is not affiliated with or endorsed by Microsoft, Spotify, Anthropic, OpenAI, Google, Meta or xAI.
