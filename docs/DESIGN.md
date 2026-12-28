# How Smooth works

This is the map: what the parts are, which rules hold them together, and the reasons that cannot be read from the code.

## What this build changes

This is levigo, a personal version of [Smooth](https://github.com/fursonek/smooth). What differs from the original:

- **Three islands.** On the left `Island::Pill`: the widgets of `left-island.json` (`core/widgets.rs`, `shell/left.rs`, [LEFT-ISLAND.md](LEFT-ISLAND.md)), with what the pill has to say where the media are. In the
  middle the apps. On the right `Island::Status`: tray icons, one button for microphone, network and sound, and the clock. `layout::three` places them,
  together in the middle or with the outer ones at the sides. The settings keep the `order` of the original, so it can still read the file.
- **Panels float** above what was pressed and the islands stay where they are. Home and Quick settings begin or end
  where the island that was clicked does.
- **Start is a choice** (`StartMenu`): that of Windows, of StartAllBack or ours. For the first two the button sends Explorer's taskbar the command of its own
  button (`taskbar::toggle_start`), and Win on its own is not touched. StartAllBack passes Start on to Windows 11 while `WinkeyFunction` in its settings is 1,
  and shows its own menu at 0. Choosing it writes 0 and remembers what was there; choosing another puts that back.
- **Power modes bring their plan along.** Windows remembers a mode under every plan but only uses it under Balanced, or one made from it.
- **A window preview has the shape of its window**, so nothing is left around the picture.
- **The menu of the volume icon is that of Windows** (`tray::volume_menu`). Explorer's icon says nothing about its message, so its window is found by its
  class, which is named after an address in `SndVolSSO.dll`, and the message is a number read from that file. If it is not found, the sound settings open.
- **The performance panel** (`platform/perf.rs`, `shell/history.rs`, `views/perf.rs`). The thread `stats` reads the counters of Windows once a second all the time and keeps the last minute, so the panel
  opens with every line filled in. A reading costs about a millisecond of processor time, and the interface hears of it only while the panel is open. The graphics card on the bar comes from the same readings.
  Seconds nobody measured (sleep, a stall) are missing in the lines rather than bridged.
- **App icons say what waits there** (`State::mark`). Four sources, the first that applies: the overlay icon the program has set, the badge a packaged app gave to
  Windows, notifications since the app was last in front, a window that flashes. Overlay icons and progress arrive through `platform/tasklist.rs`, which understands progress as Explorer does (nothing at 0 %): programs find
  the window for them by the property `TaskbandHWND` of the first `Shell_TrayWnd`, which is ours, and the messages are passed on to Explorer. Badges are read from
  the list of notifications Windows keeps. Overlay icons set before this program started are not known until the program sets them again.
- **Between the islands there is nothing.** The input window is cut to the islands, so the mouse always reached what is behind. What kept windows away is the strip
  reserved for the bar; `bar.reserve_space` decides about it. Explorer's hidden taskbar is set to hide by itself and reserves nothing.
- **The settings are a window of their own.** `Overlay::settings` makes one that is no screen but as large as they are, with an ordinary window (`win::window`) instead of the pair:
  painting, input and screen readers are the same as everywhere. What is about the bar leaves it out (`Overlay::window`, `App::ours`). It has a class of its own, because allineo looks for the
  islands by the other one.
- **What happens on the left island is a part of its own** (`ui.out.live`, `surface::Part`): it is painted on another layer than the widgets, so one thing can fade into the next while nothing
  around it is touched. The island grows towards the middle of the screen and its content is tied to the outer side, so the widgets do not move.
- **Sensors are read by others** (`core/sensors.rs`, `platform/sensors.rs`). Afterburner's shared memory is a table. RTSS has only the finished text of an overlay; the file it was made from
  says which layer shows what, and comparing the two gives names and values. Reading takes well under a millisecond, every two seconds, while something shows it.
- **The pictures in the settings** (`shell/scenes.rs`) are functions of a phase, each on a small layer of its own (`surface::Stage`), in front of one with what does not move, and at the pace of the screen (`platform/frames.rs`). They are painted again only while
  one is pointed at or the bar has just changed, never with calm or reduced motion, and not at all once the settings are closed.
- **It updates from its own releases** (`release::REPO`), never from those of the original, and counts them by date: `2026.12.1` is the first of December 2026. The original's 0.7 would be lower, and is refused for its address anyway.
- **It has a name of its own** (`NAME`) wherever the name is shown and in its folder, shortcut, startup and uninstall entries. The settings folder
  keeps the name of the original (`APP`), so both use the same settings and only one of them runs at a time: a running copy is found by its folder. Until 2026.12.1 the name
  was smooth-v.orange; `install::leave_behind` removes what a copy of that name left in Windows.

## Rules

1. **The taskbar can always be brought back.** Everything that touches it is written so that the program may die on the next line.
2. **Nothing runs when nothing happens.** The program sleeps in `GetMessageW`. There are no frames, no polling for things that can
   announce themselves, and what must be polled (processor load, for example) is polled only while it is on screen.
3. **What moves is moved by the compositor.** The program says where things should end up; Windows' own compositor gets them
   there, on its own thread and at the refresh rate of each screen. A busy program does not make a movement stutter.
4. **What can be decided without Windows is decided in `core`** and has tests.
5. **No guest code in other programs.** No injection, no hooks inside other processes, no changed system files.

## Crates

```
motion   springs; no dependencies            ┐
shapes   colours, palettes, rectangles       ├ MIT or Apache-2.0, usable on their own
compose  glass, text, small moving parts     ┘
core     settings, dates, search, parsers, which button belongs to which window
platform windows, keys, sound, media, network, notifications, taskbar, tray
shell    state, views, input, and the loop that ties them together
```

`compose` knows nothing about the shell, `platform` draws nothing, and `core` has no Windows in it.

## One screen

Each monitor has a pair of windows covering all of it:

- the **showing** window has no redirection bitmap, holds the tree of visuals and lets every click through;
- the **input** window is invisible and has a region cut to the islands and panels, so clicks elsewhere reach whatever is below.

One pair per screen, however many islands there are, is what makes a pill able to grow into a panel without any window being
resized. The same pair draws the panels, separately from the islands.
Neither window ever takes part in Alt+Tab, Win+Tab or “show desktop”.

Above the painted content come live window pictures from the window manager (`compose/thumbs.rs`).

## Glass

A `Glass` is a backdrop, a tint, a rim, a shadow and content. All of them are tied by expressions to **five numbers in one property
set**: x, y, width, height, corner radius. The springs run on those numbers. The parts cannot drift apart while the shape
changes, because none of them has a size of its own.

Three backdrops: *live* (blurred windows behind, from the host backdrop brush), *wallpaper* (a blurred picture painted once, the
cheapest that still looks like glass) and *solid* (also used when Windows is told to show no transparency).

The live backdrop shows what is behind the *window*, never the glass below in the same window. So a menu, which opens over panels, has a second
blur between backdrop and tint that takes care of those (`Glass::over`).

Windows made before the desktop is there never see through, whatever is done to their brushes. So the bar makes them anew once Explorer runs, looks at its own pixels
(`signin::no_view`) after that, after sleep and after a change of screens, and tries again when they are flat (`look_through`).

## Movement

`motion` describes springs by angular frequency and damping, and keeps an exact model of each one that runs. When a movement is
interrupted, the model supplies the position and the velocity at that moment and the next spring starts from there. This avoids asking
the compositor, whose answer would be a frame old.

Measured, because the documentation says otherwise: what the Windows spring animation calls `Period` is `1/ω`, not the time of one
oscillation.

Three things move on layers of their own, so that they never have to know about each other:

- An island sits in a *carrier* (`compose/play.rs`) that takes it over the edge of the screen and back. All islands set out from the pointer: the delay grows
  with the distance to it, and what is close starts smaller and is damped less, so it swings further. That is why the bar looks fullest where the
  pointer is. A carrier that is called back halfway turns around where it is.
- An app icon is two visuals. The outer one glides along the bar and grows under the pointer, by an expression; the inner one is squashed by a click
  and hops.
- The highlight of a button is squeezed, and a round light clipped to the button spreads from the click. It is thrown away afterwards.

To put a moving value somewhere *at once*, start an animation of a millisecond (`glass::put`). Stopping the old one and setting the value looks right
and is wrong now and then: the compositor skips a value it believes to be there already, and does not know where an animation has left it.
For the same reason a spring from a value to the same value is not started at all.

If Windows is set to show no animations, values jump and only short fades remain.

## Painting

A view is a function `fn(&mut Ui)`. It draws itself and, in the same pass, records what it is made of: clickable spots with their action and
accessible name, and things that must move (progress, wave, caret, running text). The record is then used for hit
testing, keyboard focus, hover frames and screen readers. There is no tree of widgets that could disagree with the picture.

Everything that changes has a topic (a bit). A message sets bits, and a surface repaints if it cares about one of them. Long lists are
painted in strips, only near what is visible.

Direct2D draws into composition surfaces. The device is WARP, Windows' software rasteriser: the pictures are small and
rarely change, and on the computer this was written on the driver of a hardware device alone took the program from 31 to 110 MB. The blur, the springs and the blending are done by
the compositor on the graphics card either way. The device can be lost at any time, so everything on it can be rebuilt.

Icons are taken straight from the files they are in. The usual way, `IShellItemImageFactory`, leaves every icon it has touched in a list of the shell's, at
256×256 and for as long as the process lives, which made 48 MB for some 230 apps.
A program with no icon in its file is asked for the one its window shows.

## The loop

```
wait → window procedures write events into a queue → events and messages from
threads change the state and set topics → repaint what cares → publish names
for screen readers → wait
```

A window procedure only writes down what happened. Nothing re-enters the program halfway through a change, which is what makes one
mutable `App` possible without locks.

Four things learned the hard way:

- wait in `GetMessageW` with a timer, not in `MsgWaitForMultipleObjects`: the compositor sends out changes from inside `GetMessageW`;
- `GetMessageW` handles *sent* messages without returning, so an event written down there is followed by a posted one;
- the dispatcher queue controller must live as long as its thread;
- do not touch the compositor in a tick that changes nothing, because every touch makes it draw a frame.

Slow work (files, network, icons, sound, media) lives on other threads and answers with messages.

## Keys

The low-level keyboard hook has a thread to itself and only runs a small state machine (`platform/keys.rs`, tested key by key). If the hook did
not return within the time Windows allows, it would be removed without notice, so nothing else may happen there. The machine also compares
its idea of the held keys with the real one, since key releases disappear behind the lock screen and administrator prompts. And a release always
goes where its press went: if Windows saw Ctrl go down and not come up, it would stay down for every program.

Windows opens Start when Win is released and no other key came in between. After a combination that we kept, a key without a meaning is slipped in, or it would open then too. While some games
run, even minimised, Windows takes no keys from other programs. That is tried out at every press of Win. If it fails, Windows never hears
that Win is down, and what it would have done with Win+E and the like is done by the shell (`Key::Native`). In a game only Alt+Tab
is taken, everything else stays with Windows.

Not everything that changes the volume is a key. A gesture on the touchpad goes straight to Explorer, which shows its bubble. When that window
appears and the volume changes at the same moment, the window is hidden and the pill speaks instead (`core/bubble.rs`). One without the other is
somebody else's business: a program that sets the volume by itself, or the brightness, which has the same window.

## Handing on the keyboard

Start needs the keyboard, so its window is the one in front when something is launched from it. Windows lets a program we start take over from there,
but takes that right back at the next key, and the release of Enter is one. A browser that is running already never had it. The new window would then
lie on top without the keyboard. So whoever starts something says so (`App::expect`), and the first window that is new, or that flashes because it may
not come forward, is brought to the front by us. If the keyboard has moved on in the meantime, nothing happens. If no window comes, the keyboard
goes back to where it was before Start.

## What was copied

`core/stash.rs` keeps the list, `shell/clips.rs` does everything with it. Pictures are saved the way they were copied, each in a folder
of its own, so that the file can have a name that says something wherever it is dragged to. The folder is named after the
picture, so the same one is never there twice. There is room for 60 pictures and 150 other things; what is kept for good does not count.

Pasting is a short wait rather than an action. The thing goes on the clipboard, the window from before gets the keyboard back, and Ctrl+V is only
pressed once that window has had it for a moment and *every key is up*. An Enter still held down would repeat in the other window, and in a chat that
sends the message. If the window does not come, or runs as administrator, it stays with copying, and the pill says so.

A picture counts as a screenshot if it comes from a program that takes them, or right after the keys for one. It then flies from
the pointer to its place in the pill. While the editor of the Snipping Tool is in front, each stroke copies the picture again;
only the last version is worth keeping, so it replaces the one before.

Windows runs a drag in a loop of its own until the button is let go. That loop has a thread for itself (`shell/take.rs`), which borrows the state of the
mouse from ours, or the bar would stand still for as long. Only copying is offered, so no program can take the file out of the list.
The picture on the pointer is ours: Windows draws one only over programs that ask for it, and none on the way there. It leans back from the way it
goes, and a screenshot that nobody took flies back into the pill.

## Taskbar

1. `hide` writes the current state of the taskbar to `taskbar.txt`, then sets it to hide itself and hides its windows. While the file
   exists there is something to put back.
2. The guard process waits for the main one to end, for whatever reason, and puts it back. It is started by an intermediate process that ends at once,
   so it does not belong to the process tree of the main one and “End process tree” does not reach it.
   If Explorer is down at that moment, the guard keeps trying for ten minutes.
3. If both die, the next start (or `levigo --restore`) finds the file.
4. At sign-in a task starts this program, often before Explorer (`platform/signin.rs`). Then the note is written and the bit in `StuckRects3` set that makes a taskbar hide by itself, so Explorer makes
   it outside the screen. A second and a half after it has come the registry says what it said before: without this program, the next sign-in begins with the usual taskbar. Until Explorer is there
   nobody asks it for anything, and there is no `Shell_TrayWnd` of ours, which it would take for a taskbar that is already running. `signin.log` says how long each step took, and names the parts of our own start that took 50 ms or more (`signin::step`).
5. If Explorer restarts, it broadcasts `TaskbarCreated`. The new taskbar is hidden again.

Whoever asks Explorer for something waits for its answer. That is what the thread `taskbar` is for: the interface only ever leaves a
request there and goes on, even if Explorer never answers. On the way out it waits two seconds, and leaves the rest to the guard.

The bar reserves its strip as an ordinary app bar, so maximised windows end above it. A bar that hides by itself reserves nothing.
When our tray host forwards an app bar message to Explorer, it re-allocates the shared `APPBARDATA` block for Explorer's process and
copies Explorer's updated rectangle back, so in-process, elevated, and third-party app bars work without spawning helper processes.

## Hiding

What a screen shows of the bar is one of four things (`Side` in `shell/overlay.rs`): all of it, only the pill, only a panel in the middle
of the screen, or nothing. A pure function decides, from whether the bar is unwanted there (a full-screen window, the setting, a window that
reaches it), whether the pointer called it back, whether something of it is open, and whether the pill has something to say.

- The islands are one row in the middle of the screen. A pill that comes out alone takes the middle itself, and slides to its place in the row
  if the rest of the bar follows.
- With nothing to show, the window is hidden too, so the system can hand the screen to a video or a game directly.
- The input window keeps a thread of two pixels along the edge. Touching it lights up the place at once, and 30 ms later the bar comes out
  from there. It leaves once the pointer is 80 units away.
- What is full screen has the edge to itself, without the thread. A video has buttons down there, and in many games the pointer wanders about
  unseen while the mouse turns the view.
- The space between an island and the edge belongs to the island. The pointer that called the bar is right there, so it already points at something,
  and the edge is easy to hit.
- To notice windows that come close, Smooth listens to the end of every move, and to changes of place only from the thread of the window in
  front: listened to globally, they are reported for everything that moves, the pointer included. A look every two seconds catches the rest.

A program that takes a picture of the screen lies over all of it without being a full-screen app: `wins::captures` leaves those out, for example SnippingTool, so the bar stays.

## Moving windows

A preview dragged out of the bar becomes a card of its own (`Overlay::haul`). It follows the pointer without a spring, on every
screen it touches, so between two screens each shows its part. The outline is where the window will go; no outline means that
letting go changes nothing: over the bar, over the place the preview came from, or on the same screen for a maximised window.

`wins::landing` works that out from the window as it is now, and `wins::move_to` does it. An ordinary window keeps its size,
corrected for the scale of the other screen, and its invisible edges do not count. A maximised one has to be restored first:
Windows keeps it on its screen otherwise. Everything is posted, never sent, so a program that hangs cannot take the bar with it.

The live picture is moved, not registered again, or it would blink with every step of the mouse.

## Notification-area icons

Programs send their icons to the window of class `Shell_TrayWnd`. Smooth has one of the same name in front of Explorer's, reads each request, and
passes it on unchanged, so Explorer stays up to date and takes over without a gap when Smooth ends. The layout of those requests is
not documented by Microsoft; the notes of the [ManagedShell](https://github.com/cairoshell/ManagedShell) project (Apache-2.0) were the source.
The parser accepts any bytes without panicking.

## Limits and faces

Plan limits are read, never asked for. `core/usage.rs` turns each source into the same accounts: the sessions Codex writes down, what Claude Code hands to its status
line, the history the Claude app keeps of its percentages (without when they start over; that is taken from another reading if one knows), and files or addresses in a format of our own. The same account from two sources is one account, with the newer numbers. Numbers, bars and rings say what is left, unless the settings ask for what is used.

Windows gives other programs the words of a notification but not its picture. That is in the original text, which Windows keeps in
`wpndatabase.db`; it is opened read-only, with the SQLite that comes with Windows, and only when there is a new notification. That there is one shows in the size and
the time of that file and its write-ahead log: asking Windows for the list takes several calls into another process for every notification in it, which with
50 of them was all the work an idle Smooth did (`core/looks.rs`). If reading ever stops working, the icon of the app
is shown instead.

The same text can say where a click leads. An address that anybody can open is opened; what only the sender understands is not guessed at, and the app
comes forward instead. A message never puts a window away, as a click on the icon does.

## Uninstalling

Windows has a list of apps and a list of uninstallers, and nothing that ties one to the other. `core/removal.rs` does, by the name without its
version, the program the entry shows as its icon, and the folder. A folder that holds several entries proves nothing, and two entries that fit equally
well are none. Then, and for everything without an entry, the menu leads to *Installed apps* in the settings of Windows.

Packages are removed by Windows directly, games by Steam, and the rest by their own uninstaller. Quite a few of those ask nothing, so Smooth does, and
names what the entry says: “Git”, not the “Git Bash” that was clicked. As uninstallers copy themselves elsewhere and end at once, the end of the
process means nothing. An app counts as gone when its entry is, and only then do its pins go.

## Updating

`shell/update.rs` does it, `core/release.rs` reads what GitHub says. Smooth looks for a new version 40 seconds after it starts and every six hours, and tells about each
version once. It never installs anything by itself.

A release counts if it is neither a draft nor a preview, its number is higher, and it has a file `levigo.exe` in this repository with a
SHA-256 sum. The sum is the one GitHub works out for every uploaded file. Nothing is run before size and sum match and `release::program` has read the file as a whole
program for 64-bit Windows: Windows would say that a file is not one in a window that waits for a click, so that window is switched off around the start as well. The sum guards against a broken download, not
against somebody who can publish releases here; that would take a signature.

A running program cannot be overwritten, but another file can take its name if its own has a second one. So:

1. The download goes next to the program as `levigo.new.exe`, and has to answer `--version` with `levigo x.y.z`, the version it was announced as.
   A file for another processor, or one that a virus scanner took away, fails here, while nothing has changed yet.
2. The program gets the second name `levigo.old.exe`, and the new one takes the name `levigo.exe` in a single step. There is a whole program under that name at every
   moment, also if the power goes. A drive without second names (FAT) needs two steps.
3. `levigo.old.exe --handover` waits for the running copy to end, starts the new one and watches it for 20 seconds. If it ends badly or has no
   windows by then, the old file takes the name back in the same way, the old version starts, and says what happened.
4. The new copy deletes `levigo.old.exe` once that is over.

So two things have to stay as they are, because older versions rely on them: the name of the file in a release, and the answer to `--version`.

Settings and `left-island.json` are in another folder and are not touched.

## Files

In `%LOCALAPPDATA%\Smooth` (or the folder in `SMOOTH_HOME`):

| | |
|---|---|
| `config.toml` | settings; a wrong value falls back alone, an unreadable file is kept as `config.broken.toml` |
| `todos.json`, `events.json`, `stash.json`, `screen.json` | your data |
| `stash` | the pictures that were copied |
| `taskbar.txt` | there only while the taskbar is hidden |
| `timer.json` | there only during an update: the timer that was running |
| `update.json` | which version ran last, and which one you have been told about |
| `claude.json` | the last plan limits Claude Code reported |
| `crash.txt` | the last panic, if there was one; it is not sent anywhere |

Every file is written next to the old one and then swapped in, so a power cut leaves either the old or the new version.

`left-island.json` belongs to others as much as to the settings. Before a change from outside is taken over, what was there goes to `left-island.previous.json`; further changes within
ten minutes do not replace it. `core/agent.rs` writes the request for an AI agent. levigo starts none and sends nothing: people paste the text where they like.

`cleared.txt` has the numbers of the notifications that were cleared while Windows still lists them, so that a restart does not bring them back.

## Trying things

- `levigo --try` starts beside the taskbar and takes no keys.
- `levigo --render <view> out.png [light] [pl|ru] [scale=1.5] [wall=picture.jpg]` paints one view with made-up data and no window: `bar`, `home`,
  `month`, `notes`, `start`, `search`, `clips`, `clips-pictures`, `shot`, `quick`, `wifi`, `sound`, `weather`, `switcher`, `settings-look`, `widget-ai`, `pill-timer`, `update`, `updating`…
- `SMOOTH_HOME` is the data folder. Two copies with different folders can run at once.
- `SMOOTH_SCREEN=1` uses that monitor only, counted from 0; `1,2` uses both. `SMOOTH_TEST=1` is for automatic checks: the program takes neither the focus nor the clipboard.
- `cargo run -p smooth-platform --example probe -- <part>` prints what the platform layer sees.

## Left out on purpose

- An assistant to chat with: not before 1.0. It needs keys, a renderer for answers, and a good reason to be in a shell.
- Updates that install themselves: a shell should not restart in the middle of something.
- Replacing Win+Tab and virtual desktops: Windows has no public interface for them.
