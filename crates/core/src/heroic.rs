//! The list Heroic keeps of the games it has brought from GOG, `gog_store/installed.json`.

/// The folder of the game with that number.
pub fn folder(text: &str, id: &str) -> Option<String> {
    // each game is a group of its own, and there is none inside another
    let groups = text.split('{').map(|rest| rest.split('}').next());
    let game = (groups.flatten()).find(|game| value(game, "appName").as_deref() == Some(id))?;
    value(game, "install_path")
}

/// The text under that name. Letters written by their number (`\u0418`) are read as such.
fn value(group: &str, name: &str) -> Option<String> {
    let after = group.split_once(&format!("\"{name}\""))?.1;
    let mut letters = after.trim_start().strip_prefix(':')?.trim_start().chars();
    if letters.next()? != '"' {
        return None;
    }
    let mut out = String::new();
    loop {
        match letters.next()? {
            '"' => return Some(out),
            '\\' => match letters.next()? {
                'u' => {
                    let digits: String = letters.by_ref().take(4).collect();
                    out.push(char::from_u32(u32::from_str_radix(&digits, 16).ok()?)?);
                }
                letter => out.push(letter),
            },
            letter => out.push(letter),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_is_that_of_the_game_asked_for() {
        let text = r#"{ "installed": [
            { "appName": "1", "is_dlc": false, "install_path": "/games/Other" },
            { "install_path": "/home/\u0410нна/Games \"x\"/Arcanum", "version": null, "appName": "2" }
        ] }"#;
        assert_eq!(folder(text, "1").as_deref(), Some("/games/Other"));
        assert_eq!(
            folder(text, "2").as_deref(),
            Some("/home/Анна/Games \"x\"/Arcanum")
        );
        assert_eq!(folder(text, "3"), None);
        for broken in [
            "",
            "{",
            r#"{"appName":"1"}"#,
            r#"{"appName":"1","install_path":7}"#,
        ] {
            assert_eq!(folder(broken, "1"), None, "{broken}");
        }
    }
}
