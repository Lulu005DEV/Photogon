//! The name a text layer has until someone renames it: its first words.

/// About how many characters of the text the name shows.
const LONGEST: usize = 30;

/// The first words of `text`, or nothing while it is empty.
pub fn of(text: &str) -> String {
    let mut name = String::new();
    for word in text.split_whitespace() {
        let room = LONGEST.saturating_sub(name.chars().count());
        if !name.is_empty() {
            if word.chars().count() + 1 > room {
                break;
            }
            name.push(' ');
        }
        name.extend(word.chars().take(LONGEST));
    }
    name
}

/// The new name after an edit, if the old one was still automatic.
pub fn follow(name: &str, before: &str, after: &str) -> Option<String> {
    let old = of(before);
    let new = of(after);
    let automatic = old == name || (old.is_empty() && name.starts_with("Text"));
    (automatic && !new.is_empty() && new != name).then_some(new)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_is_the_first_words() {
        assert_eq!(of("  Hello\nthere  world "), "Hello there world");
        assert_eq!(
            of("One two three four five six seven eight"),
            "One two three four five six"
        );
        assert_eq!(of(&"x".repeat(80)).len(), 30);
        assert_eq!(of(" \n"), "");
    }

    #[test]
    fn it_follows_the_text_until_the_layer_is_renamed() {
        assert_eq!(follow("Text 1", "", "Hi"), Some("Hi".into()));
        assert_eq!(follow("Hi", "Hi", "Hi you"), Some("Hi you".into()));
        assert_eq!(follow("Title", "Hi", "Hi you"), None);
        assert_eq!(follow("Hi", "Hi", ""), None, "keeps the last name it had");
    }
}
