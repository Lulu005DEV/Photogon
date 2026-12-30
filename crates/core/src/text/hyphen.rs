//! Where English words may be split at the end of a line.

use std::sync::LazyLock;

use hyphenation::{Hyphenator, Language, Load, Standard};

/// The patterns for American English, by which TeX splits words.
static PATTERNS: LazyLock<Option<Standard>> = LazyLock::new(|| {
    let mut found = Standard::from_embedded(Language::EnglishUS).ok()?;
    // Letters to leave before and after a hyphen, as Photoshop starts with.
    found.minima = (2, 2);
    Some(found)
});

/// Shorter words stay whole.
const SHORTEST: usize = 6;

/// The places in `chars` a word may be split before.
pub fn places(chars: &[char]) -> Vec<usize> {
    let Some(patterns) = PATTERNS.as_ref() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut from = 0;
    for word in chars.split(|c| !c.is_alphabetic()) {
        let start = from;
        from += word.len() + 1;
        if word.len() < SHORTEST {
            continue;
        }
        let text: String = word.iter().flat_map(|c| c.to_lowercase()).collect();
        // Letters that change their number in lower case would shift places.
        if text.chars().count() != word.len() {
            continue;
        }
        let breaks = patterns.hyphenate(&text).breaks;
        out.extend(breaks.iter().map(|&at| start + text[..at].chars().count()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn split(text: &str) -> String {
        let chars: Vec<char> = text.chars().collect();
        let at = places(&chars);
        let parts = chars.iter().enumerate().flat_map(|(i, c)| {
            let mark = at.contains(&i).then_some('-');
            mark.into_iter().chain([*c])
        });
        parts.collect()
    }

    #[test]
    fn long_words_are_split_between_syllables() {
        assert_eq!(split("a hyphenation"), "a hy-phen-a-tion");
        assert_eq!(split("Table 12, tables."), "Table 12, ta-bles.");
        assert_eq!(split("incomprehensible"), "in-com-pre-hen-si-ble");
    }
}
