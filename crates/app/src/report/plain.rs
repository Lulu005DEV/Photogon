//! Taking names out of what a report says about a problem.

/// A word that is, or ends, the name of a file: it has slashes, or a point
/// with a few letters after it.
fn names_a_file(word: &str) -> bool {
    let word = word.trim_matches(|c: char| ",;:!?()[]{}'’.".contains(c));
    let slashed = word.contains(['/', '\\']) && word.chars().any(char::is_alphabetic);
    let ending = word.rsplit_once('.').is_some_and(|(front, end)| {
        let letters = end.chars().any(char::is_alphabetic);
        !front.is_empty() && letters && end.len() <= 5 && end.chars().all(char::is_alphanumeric)
    });
    slashed || ending
}

/// Drops what stands between two marks, which stay.
fn without_quoted(text: &str, open: char, close: char) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in text.chars() {
        match c {
            c if inside && c == close => {
                inside = false;
                out.push('…');
                out.push(c);
            }
            _ if inside => {}
            c if c == open => {
                inside = true;
                out.push(c);
            }
            c => out.push(c),
        }
    }
    if inside {
        out.push('…');
    }
    out
}

/// The text without names: of files, whose names can have spaces, so all of
/// the clause goes; and of layers, which stand in quotes or after "layers:".
pub fn plain(text: &str) -> String {
    let mut text = without_quoted(text, '“', '”');
    text = without_quoted(&text, '"', '"');
    if let Some(at) = text.find("(layers: ") {
        let rest = text[at..].find(')').map_or("", |e| &text[at + e + 1..]);
        text = format!("{}(layers: …){rest}", &text[..at]);
    }
    let mut out = String::new();
    let ends = [':', ';', ',', '\n'];
    for clause in text.split_inclusive(ends) {
        let body = clause.trim_end_matches(ends);
        let words: Vec<&str> = body.split_whitespace().collect();
        match words.iter().rposition(|w| names_a_file(w)) {
            Some(last) => {
                let rest = std::iter::once("…").chain(words[last + 1..].iter().copied());
                out.push_str(&rest.collect::<Vec<_>>().join(" "));
            }
            None => out.push_str(&words.join(" ")),
        }
        out.push_str(&clause[body.len()..]);
        if !out.ends_with('\n') {
            out.push(' ');
        }
    }
    out.trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::plain;

    #[test]
    fn names_of_files_and_layers_are_left_out() {
        for (text, wanted) in [
            ("Could not save: disk full", "Could not save: disk full"),
            ("My holiday 2026.psd: it is damaged", "…: it is damaged"),
            (
                "The file C:\\Users\\Ann\\a b.png is gone",
                "The file C: … is gone",
            ),
            (
                "The brush “Ann's best” could not be saved",
                "The brush “…” could not be saved",
            ),
            (
                "Kept as pixels (layers: Ann, Bob) here",
                "Kept as pixels (layers: …) here",
            ),
            (
                "/home/ann/x: Permission denied (os error 13)",
                "…: Permission denied (os error 13)",
            ),
            ("Photogon 0.3.5 at 1.25", "Photogon 0.3.5 at 1.25"),
        ] {
            assert_eq!(plain(text), wanted);
        }
    }

    #[test]
    fn nothing_of_a_name_with_spaces_or_an_open_quote_stays() {
        for text in [
            "Could not open Ann and Bob.jpeg",
            "Could not open “Ann and Bob",
            "Ann\\Bob: no",
        ] {
            let out = plain(text);
            assert!(!out.contains("Ann") && !out.contains("Bob"), "{out}");
        }
    }
}
