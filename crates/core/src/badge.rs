//! The marks on app icons: how many things wait there.

/// What an app wants to say with its icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Badge {
    Count(u32),
    /// Something, without saying how much.
    Dot,
}

/// The badge a packaged app has given to Windows: `<badge value="3"/>`, or a word for one of its symbols.
pub fn parse(xml: &str) -> Option<Badge> {
    let (_, rest) = xml.split_once("<badge")?.1.split_once("value=")?;
    let quote = rest.chars().next().filter(|c| "'\"".contains(*c))?;
    let value = rest[1..].split(quote).next()?.trim();
    match value.parse::<u32>() {
        Ok(0) => None,
        Ok(n) => Some(Badge::Count(n)),
        // These say that everything is fine, or nothing at all.
        Err(_) => (!["", "none", "available", "playing", "paused", "activity"].contains(&value)).then_some(Badge::Dot),
    }
}

/// What fits on an icon.
pub fn short(n: u32) -> String {
    if n > 99 {
        "99+".into()
    } else {
        n.to_string()
    }
}

/// How many dots stand below an icon with so many windows. More than four are no longer counted at a glance.
pub fn dots(windows: usize) -> usize {
    windows.min(4)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_badges() {
        assert_eq!(parse(r#"<badge value="11"/>"#), Some(Badge::Count(11)));
        assert_eq!(parse("<?xml version='1.0'?><badge version='1' value='newMessage'/>"), Some(Badge::Dot));
        for nothing in ["", "<badge/>", r#"<badge value="0"/>"#, r#"<badge value="none"/>"#, r#"<badge value="#, "<toast value='3'/>"] {
            assert_eq!(parse(nothing), None, "{nothing}");
        }
    }
}
