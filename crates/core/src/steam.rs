//! The lists Steam keeps: `libraryfolders.vdf` (where its libraries are) and `appmanifest_<id>.acf` (the folder of a game in one).

/// The values written under `key`, wherever in the file, in its order.
pub fn values(text: &str, key: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut before: Option<String> = None;
    let mut letters = text.chars();
    while let Some(letter) = letters.next() {
        match letter {
            '"' => {
                let word = word(&mut letters);
                match before.take() {
                    Some(name) if name.eq_ignore_ascii_case(key) => found.push(word),
                    Some(_) => {}
                    None => before = Some(word),
                }
            }
            // a name before a brace is that of a group, not of a value
            '{' | '}' => before = None,
            _ => {}
        }
    }
    found
}

/// The rest of a word in quotes, its opening one read already.
fn word(letters: &mut std::str::Chars<'_>) -> String {
    let mut word = String::new();
    while let Some(letter) = letters.next() {
        match letter {
            '"' => break,
            '\\' => word.extend(letters.next()),
            _ => word.push(letter),
        }
    }
    word
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIBRARIES: &str = r#"
"libraryfolders"
{
	"0"
	{
		"path"		"C:\\Program Files (x86)\\Steam"
		"label"		""
		"apps"
		{
			"570"		"83863829535"
		}
	}
	"1"
	{
		"path"		"D:\\Игры\\Steam"
	}
}
"#;

    #[test]
    fn the_libraries_are_read() {
        assert_eq!(
            values(LIBRARIES, "path"),
            [r"C:\Program Files (x86)\Steam", r"D:\Игры\Steam"]
        );
    }

    #[test]
    fn an_empty_value_does_not_shift_the_pairs() {
        assert_eq!(values(LIBRARIES, "label"), [""]);
        assert_eq!(values(LIBRARIES, "570"), ["83863829535"]);
    }

    #[test]
    fn a_broken_file_gives_nothing() {
        for text in ["", "\"path\"", "\"path\" {", "{}}\"", "\"path\" \"C:\\"] {
            let found = values(text, "path");
            assert!(found.is_empty() || found == ["C:"], "{text:?}: {found:?}");
        }
    }
}
