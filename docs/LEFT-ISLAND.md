# The file of the left island

What the island on the left shows is in `%LOCALAPPDATA%\Smooth\left-island.json`. *Settings → Left island* writes it, and so can you: a change shows as
soon as the file is saved. The first time, it is made from what was on the bar before.

```json
{
  "widgets": [
    { "type": "cpu", "show": ["icon", "value", "chart"] },
    { "type": "gpu", "card": "RTX", "label": "RTX", "show": ["label", "value", "detail"], "color": "#4ade80" },
    { "type": "memory", "show": ["icon", "value"] },
    { "type": "disk", "drive": "D", "what": "activity" },
    { "type": "divider" },
    { "type": "clock", "zone": 9, "label": "Tokyo" },
    { "type": "file", "path": "C:\\scripts\\status.txt", "label": "Build", "open": "https://example.com/builds" },
    { "type": "launch", "open": "https://github.com", "show": ["icon"] },
    { "type": "weather" },
    { "type": "media" }
  ]
}
```

They stand on the bar in this order. A widget can be there more than once, for example one for each disk; only `media` cannot. If the screen
is too narrow for all of them and the apps, the last ones are left out.

## Widgets

| `type` | shows | `show` can have | of its own |
|---|---|---|---|
| `cpu` | load of the processor, `detail`: a reading beside it | `icon` `label` `value` `detail` `chart` | `sensor`: which reading, `CPU temperature` without it |
| `gpu` | load of a graphics card, `detail`: temperature | `icon` `label` `value` `detail` | `card`: part of its name |
| `memory` | memory in use, `detail`: how much that is | `icon` `label` `value` `detail` | |
| `disk` | a disk | `icon` `label` `value` `detail` | `drive`: its letter; `what`: `free` or `activity` |
| `network` | down and up | `icon` `value` `chart` | |
| `sensor` | a temperature, a clock, power, a fan, FPS | `icon` `label` `value` `chart` | `sensor`: which, see below |
| `weather` | needs a town in the settings; `detail`: high and low | `icon` `label` `value` `detail` | |
| `media` | the song, and timers, notifications, the volume | | |
| `clock` | the time, with 12 or 24 hours as in the settings; `detail`: the day | `icon` `label` `value` `detail` | `zone`: hours from UTC, such as `5.5` |
| `text` | words of yours | | `text` |
| `file` | the first line of a text file, read every five seconds; `–` while there is none | `icon` `label` `value` | `path` |
| `launch` | a button | `icon` `label` | `open` |
| `ai` `github` `screen-time` `wallpaper` | as set in the settings | | |
| `divider` | a line | | |
| `space` | nothing | | `width`: 2 to 200 |

## Sensors

levigo reads no sensors itself, as that takes a driver. It shows what other programs measure:

- **RTSS** with an overlay made in its Overlay Editor: every value that is in the overlay, whether it can be seen at the moment or not. FPS and frame time come from RTSS itself, while a game runs.
- **MSI Afterburner**: everything ticked under *Settings → Monitoring*. It has to be measuring; *Pause* in its monitoring window stops that.

If both know the same, RTSS is asked first. *Settings → Left island* lists what there is right now. In the file the names are those of the two programs:

```json
{ "type": "sensor", "sensor": "CPU temperature", "show": ["label", "value", "chart"], "color": "#7dd3fc" },
{ "type": "sensor", "sensor": "GPU1 power", "label": "GPU" },
{ "type": "sensor", "sensor": "Framerate" },
{ "type": "sensor", "sensor": "CPU3 clock" }
```

Others are `Frametime`, `CPU usage`, `CPU power`, `CPU clock`, `GPU1 usage`, `GPU1 temperature`, `GPU1 memory usage`, `GPU1 fan speed` and `RAM usage`. A sensor nobody measures at the moment is
not on the bar, and comes back by itself. From 85 °C on a temperature turns yellow, from 95 °C on red; `alert` changes that.

## For all of them

- `show`: which pieces, see above. Without it, what suits the widget.
- `label`: a name of your own, up to 24 letters.
- `color`: `#rrggbb` for rings, charts and texts. Without it the accent colour.
- `open`: what a click opens instead of the usual: an address, a file, a folder, a program, or the id of an app.

## One quiet group

`cpu`, `gpu`, `memory`, `disk` and `sensor` can be words and numbers only, like the performance overlay of Steam: `CPU 7% 48°C  GPU 3% 41°C  RAM 38%  DISK 412 GB free`.
Neighbours with the same `style` read as one group.

```json
{ "type": "cpu", "style": "line" },
{ "type": "gpu", "style": "line" },
{ "type": "memory", "style": "line", "alert": 80 },
{ "type": "disk", "style": "line", "alert": 0 },
{ "type": "divider" },
{ "type": "weather" }
```

- `style`: `line`, `stacked` (names above the values) or `plate` (a line on a surface of its own). Without it a widget looks as it always did.
- `show` can have `label`, `value` and `detail`; a `sensor` has no `detail`. `cpu` then has its temperature with it, as long as MSI Afterburner or RTSS measures it.
- `alert`: from where on a value turns yellow, and some way above it red: degrees for `cpu`, `gpu` and a temperature, per cent in use for `memory` and `disk`. 85 and 90 without it, `0` for never.
- `color` is that of the names. Without it they are dim.

*Settings → Left island → Computer readings* makes such a group of what is there.

## Mistakes

- A widget that makes no sense is left out and named in the settings. The others stay, and the entry stays in the file.
- If the file cannot be read at all, the island stays as it was and the settings say in which line the mistake is. Changing something in
  the settings then writes a new file and keeps yours as `left-island.broken.json`.
- Names this version does not know are kept.
- Without the file, the next start makes a new one from the old settings.
- When another program changes the file, the settings can undo it, and what was there before is kept as `left-island.previous.json`.
