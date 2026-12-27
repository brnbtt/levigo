//! What somebody hands to an AI agent of theirs so that it can arrange the island on the left. levigo itself talks to nobody: it writes the
//! request, and the agent writes the file.
use crate::sensors::Reading;
use crate::widgets::{Kind, Layout};

/// What there is in the request that others might not have to know, in the words of the layout.
pub fn gives_away(l: &Layout, path: &str) -> Vec<String> {
    let mut v = vec![path.to_string()];
    for w in &l.widgets {
        v.extend([&w.path, &w.open, &w.text, &w.label].into_iter().filter(|s| !s.is_empty()).cloned());
    }
    v.dedup();
    v
}

/// `guide`: the description of the file. `path`: where it is, `before`: where the one before it is kept.
/// `unset`: kinds of widgets that wait for something in the settings.
pub fn request(wish: &str, l: &Layout, path: &str, before: &str, guide: &str, sensors: &[Reading], unset: &[&str]) -> String {
    let wish = wish.trim();
    let have: Vec<String> = sensors.iter().map(|r| format!("- `{}`, now {}", r.name, r.text().0)).collect();
    let sensors = if have.is_empty() {
        "None right now: neither MSI Afterburner nor an RTSS overlay is measuring. Use a `sensor` only if the wish needs one, and then say that one of the two has to run.".into()
    } else {
        have.join("\n")
    };
    let missing = if l.widgets.iter().any(|w| w.kind == Kind::Media) { "" } else { "There is no `media` widget at the moment; add one only if the wish is about songs.\n" };
    let unset: String = unset.iter().map(|k| format!("`{k}` is not set up yet and shows nothing until that is done in the settings of levigo. If the wish needs it, tell me.\n")).collect();
    format!(
        r#"Please change the left part of my taskbar. It belongs to levigo, a taskbar for Windows 11, and what it shows is described by one JSON file.

# What I want

{wish}

# What to do

1. Edit this file: `{path}`
2. Change only what my wish is about. Keep the other widgets, their order and every key you do not know.
3. Write it as UTF-8, whole and in one go, at exactly that path, whichever folder you are working in. levigo sees the change by itself within a second. Nothing has to be started or restarted.
4. Then read the file once more and check that it is valid JSON and that every `type` and every piece in `show` is in the reference below.
5. Tell me in a few words what you changed. If part of my wish cannot be done with these widgets, say so plainly instead of choosing something similar.

If you cannot write files on this computer, reply with the complete new contents of the file in one code block and nothing left out. Then tell me to open `{path}` with Notepad, replace everything in it with that, and save.

If I do not say where something goes, put it beside what it belongs to: when there is too little room, the last widgets are left out first. If I do not say how it looks, take a short label and the value.

It has to fit: together the widgets have about half the width of a screen, so prefer short labels, and use `show` to leave out what I did not ask for.

# If no widget can do it

The `file` widget shows the first line of a text file and reads it every five seconds. So a small script can supply anything else. If that is needed:

- Show me the script and explain what it does, how often it runs and what it contacts, and wait for my yes before you create or start anything or change the file above.
- Use PowerShell or something that is installed already. No administrator rights, no passwords or keys in the script.
- Let it write one short line (up to 40 characters) to a text file next to the script, and point the widget's `path` there.
- Start it with a task in the Windows Task Scheduler that runs only while I am signed in, without a window, and tell me the name of the task and how to remove it.
- Do not put any of these files into the folder of `left-island.json`. If you cannot create files, give me the script and the steps instead.

# How to undo it

levigo keeps the layout from before your change in `{before}`, and *Settings → Left island* has a button that brings it back. Do not touch that file.

# The file as it is now

```json
{}```
{missing}{unset}
# Sensors on this computer

{sensors}

# Reference

{}
"#,
        l.text(),
        // Its headings are below the ones here.
        guide
            .trim()
            .lines()
            .skip_while(|l| l.starts_with("# "))
            .map(|l| if l.starts_with("## ") { format!("#{l}") } else { l.to_string() })
            .collect::<Vec<_>>()
            .join("\n")
            .trim()
            .replace(r"%LOCALAPPDATA%\Smooth\left-island.json", path)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_request_has_everything_in_it() {
        let l = Layout::parse(r#"{"mine":1,"widgets":[{"type":"cpu"},{"type":"launch","open":"https://intranet.example","label":"Work"},{"type":"file","path":"C:\\Users\\a\\x.txt"}]}"#).unwrap();
        let s = [Reading { name: "CPU temperature".into(), value: 51.0, unit: "°C".into() }];
        let t = request(
            "  show the temperature ",
            &l,
            r"C:\d\left-island.json",
            r"C:\d\left-island.previous.json",
            "# The file\n\nIt is `%LOCALAPPDATA%\\Smooth\\left-island.json`.\n\nWords.\n\n## Widgets\n\n| `cpu` |",
            &s,
            &["weather"],
        );
        for part in [
            "\nshow the temperature\n",
            r"`C:\d\left-island.json`",
            r"`C:\d\left-island.previous.json`",
            "\"mine\": 1",
            "- `CPU temperature`, now 51 °C",
            "### Widgets",
            "There is no `media`",
            "`weather` is not set up",
        ] {
            assert!(t.contains(part), "{part}\n{t}");
        }
        assert!(!t.contains("%LOCALAPPDATA%"));
        assert!(!t.contains("# The file\n\nWords") && !t.contains("}```\n{"));
        assert!(request("x", &l, "", "", "", &[], &[]).contains("None right now"));
        assert_eq!(gives_away(&l, "p"), ["p", "https://intranet.example", "Work", r"C:\Users\a\x.txt"]);
    }
}
