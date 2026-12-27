<h1 align="center">levigo</h1>
<p align="center">A bar of glass islands in place of the Windows 11 taskbar, that looks and behaves the way you set it.<br><em>Lèvigo</em> is Italian for “I smooth, I polish”.</p>
<p align="center"><a href="#install">Install</a> · <a href="docs/LEFT-ISLAND.md">Build your own left island</a> · <a href="CHANGELOG.md">What is new</a></p>

![The bar: widgets on the left, apps with badges, progress and a dot for each window in the middle, network, sound and clock on the right](docs/images/bar.png)

> A personal fork of **[Smooth](https://github.com/fursonek/smooth) by fursonek and its contributors**, who made the glass, the motion and most of what
> is described here. Changed since December 2026 and under the same licence. They do not support it, so please do not report its problems there.

It is one native program written in Rust and drawn by the compositor of Windows. No browser engine, no service, no account. Tried on one build of
Windows 11, 26300, on x64.

## The bar

**Left: yours.** Processor, graphics cards, memory, disks, network, weather, music, clocks of other time zones, text, the first line of any file,
shortcuts and more. With MSI Afterburner or an RTSS overlay also CPU temperature, power, clocks, fans and FPS. Choose, arrange and adjust them in the settings, or write the [file](docs/LEFT-ISLAND.md) yourself; the bar follows as you save. Timers,
notifications, screenshots, login codes and the volume appear there too, for as long as they matter. A click on a reading opens the performance panel, with every
processor core, disk and graphics card.

**Middle: Start and your apps.** The button and the Windows key open the Start menu you choose: that of Windows 11, of
[StartAllBack](https://www.startallback.com) if it is installed, or Smooth's own with its search. App icons tell you

- how many windows are open, one dot for each, up to four;
- how many notifications have come since you last looked, or the badge the app sets itself;
- how far a download or a copy has got;
- that a window wants you: the icon turns amber.

Point at an icon for live previews. Drag a preview to put that window somewhere else.

**Right: what belongs there.** Tray icons with their own menus, one button for microphone, network and sound, and the clock. The button opens quick settings laid out
like those of Windows 11, the clock opens the home panel: calendar, notifications, to-do list, timer, music and the last things you copied. A
right click on the volume gives the menu of Windows.

| | |
|---|---|
| ![Quick settings](docs/images/quick.png) | ![The performance panel](docs/images/performance.png) |

## Settings

The choices that change how things look or move come with a small moving picture of it, and everything applies at once. Right-click the bar and choose *Settings*; the settings are a window like any other.

![The settings, with pictures of each theme and background](docs/images/settings.png)

- **Islands:** how round each one is, shadow, outline, tint, the space between them, inside them and to the edges of the screen, down to nothing.
- **Bar:** bottom or top, islands together or at the sides, when it hides, what each screen shows. Maximised windows stop above the islands or fill the screen behind them.
  Between the islands there is nothing: clicks go to what is behind.
- **Left island:** the widgets. Drag them into order, or describe what you want and paste the request levigo writes into your AI agent.

| | |
|---|---|
| ![Roundness, shadow and outline of the islands](docs/images/islands.png) | ![The widgets of the left island](docs/images/left-island.png) |

With calm motion, or animations switched off in Windows, the pictures stand still.

## Keys

| | |
|---|---|
| <kbd>Win</kbd> | the Start menu you chose |
| <kbd>Win</kbd>+<kbd>1</kbd>…<kbd>9</kbd> | that app on the bar; with <kbd>Shift</kbd> a new window |
| <kbd>Win</kbd>+<kbd>A</kbd> | quick settings |
| <kbd>Win</kbd>+<kbd>N</kbd> | notifications |
| <kbd>Win</kbd>+<kbd>V</kbd> | what you copied, with pictures and a search |
| <kbd>Win</kbd>+<kbd>Ctrl</kbd>+<kbd>V</kbd> | volume of each app |
| <kbd>Alt</kbd>+<kbd>Tab</kbd> | live windows; type to filter |

Each can be handed back to Windows under *Settings → Shortcuts*.

## Install

Take `levigo.exe` from the [newest release](https://github.com/brnbtt/levigo/releases/latest) and run it with `--install`. A copy of this fork under its earlier name, smooth-v.orange, is replaced and its settings stay. Or build it, with [Rust](https://rustup.rs) and the
Visual Studio C++ build tools:

```
cargo build --release
target\release\levigo.exe --try         beside the Windows taskbar, nothing hidden, no keys taken
target\release\levigo.exe --install     copies it to your programs, with a shortcut
```

*Settings → General → Start with Windows* starts it when you sign in, with a task in the Task Scheduler of Windows: what is in the usual list waits until Explorer
has time for it. How the last sign-ins went is in `signin.log`, next to the settings. To remove it, use *Installed apps* in Windows.

New versions come from the releases of this repository only, never from the original. The bar tells you once when there is one, and a click brings it; nothing is
installed by itself. Your settings and your left island stay. The download is compared with the size and SHA-256 sum GitHub gives for it and tried before it takes the
place of the old one, and if it does not start, the old one comes back. Switch the looking off, or look now, under *Settings → About*.

Settings are in `%LOCALAPPDATA%\Smooth`, the same folder the original Smooth uses. The two can take turns, but only one runs at a time.

## Your taskbar comes back

What the taskbar was like is written down before it is hidden. A second, tiny process waits for the first: when that quits, crashes or is killed, the taskbar returns.
Nothing is injected into other programs and no system file is changed. If all else fails, run `levigo --restore`.

## Privacy

No telemetry, no account. GitHub is asked for new versions a few times a day, unless you switch that off. The rest goes online only if you switch it on: weather (your town's coordinates to [Open-Meteo](https://open-meteo.com)), calendars at the
addresses you add, your public GitHub contributions, and AI limits from `https://` addresses you add. What you copied, notes and screen time stay in a
folder on your computer. Choosing StartAllBack changes one of its settings, and choosing another Start menu puts it back.

## Good to know

- A badge an app put on its taskbar button before this program started shows only once the app sets it again.
- Thumbnail buttons and jump lists of the Windows taskbar are not there.
- While a program that runs as administrator is in front, Windows keeps its keys to itself.
- Texts added in this fork are in English only; the rest speaks 16 languages.
- `left-island.json` and `config.toml` can be edited by hand. A mistake costs one value, not the file.

## The code

[docs/DESIGN.md](docs/DESIGN.md) explains how it works and why, [CONTRIBUTING.md](CONTRIBUTING.md) how to build and check a change.

## Licence

Free software under the [GNU GPL, version 3](LICENSE), like the original. The crates `motion`, `shapes` and `compose` can also be used under MIT or Apache 2.0. Weather
data by Open-Meteo, CC BY 4.0. An independent project, not connected with Microsoft.
