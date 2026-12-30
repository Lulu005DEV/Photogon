//! Spell checking with a bundled Hunspell dictionary and the pure Rust
//! `spellbook` checker.

use std::collections::HashSet;
use std::ops::Range;

use spellbook::Dictionary;

const AFF: &str = include_str!("../../assets/dict/en_US.aff");
const DIC: &str = include_str!("../../assets/dict/en_US.dic");

pub struct Speller {
    dict: Dictionary,
    /// Words skipped for now (lower case).
    ignored: HashSet<String>,
}

fn tidy(word: &str) -> String {
    word.replace(['\u{2019}', '\u{2018}'], "'")
}

impl Speller {
    /// The bundled American English dictionary.
    pub fn english() -> Option<Self> {
        Some(Self {
            dict: Dictionary::new(AFF, DIC).ok()?,
            ignored: HashSet::new(),
        })
    }

    pub fn is_ok(&self, word: &str) -> bool {
        let word = tidy(word);
        self.ignored.contains(&word.to_lowercase()) || self.dict.check(&word)
    }

    pub fn suggest(&self, word: &str) -> Vec<String> {
        let mut out = Vec::new();
        self.dict.suggest(&tidy(word), &mut out);
        out
    }

    /// Skips the word until the program ends.
    pub fn ignore(&mut self, word: &str) {
        self.ignored.insert(tidy(word).to_lowercase());
    }

    /// Teaches the dictionary a word (for this run).
    pub fn add(&mut self, word: &str) {
        // A plain entry with no affix flags; a word that cannot be parsed
        // is ignored instead.
        if self.dict.add(&tidy(word)).is_err() {
            self.ignore(word);
        }
    }

    /// Character ranges of the words in `text` that are not in the
    /// dictionary. Words with digits and all capital letter words (acronyms)
    /// are left alone.
    pub fn mistakes(&self, text: &str) -> Vec<Range<usize>> {
        let chars: Vec<char> = text.chars().collect();
        let mut out = Vec::new();
        let mut i = 0;
        while i < chars.len() {
            if !chars[i].is_alphanumeric() {
                i += 1;
                continue;
            }
            let start = i;
            while i < chars.len()
                && (chars[i].is_alphanumeric() || (is_apostrophe(chars[i]) && inside(&chars, i)))
            {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            let plain = word.chars().count() < 2
                || word.chars().any(|c| c.is_ascii_digit())
                || (word.chars().all(|c| !c.is_lowercase()));
            if !plain && !self.is_ok(&word) {
                out.push(start..i);
            }
        }
        out
    }
}

fn is_apostrophe(c: char) -> bool {
    matches!(c, '\'' | '\u{2019}')
}

/// An apostrophe between two letters belongs to the word.
fn inside(chars: &[char], i: usize) -> bool {
    i > 0 && chars.get(i + 1).is_some_and(|c| c.is_alphabetic())
}
