//! Curly quotes for text typed on the picture.

use crate::app::PhotogonApp;

/// What typing `text` puts in: curly quotes if Preferences asks for them.
pub(super) fn typed(app: &PhotogonApp, text: String) -> String {
    if app.settings.view.smart_quotes {
        curly(&text, before_caret(app))
    } else {
        text
    }
}

/// The character in front of the caret, if there is one.
fn before_caret(app: &PhotogonApp) -> Option<char> {
    let session = app.tools.text.as_ref()?;
    let start = session.selection().start;
    let spec = super::spec_of(app, session.layer)?;
    start.checked_sub(1).and_then(|i| spec.text.chars().nth(i))
}

/// Straight quotes turned the way they are used: opening after a space, a
/// bracket or nothing, closing (or an apostrophe) after anything else.
fn curly(typed: &str, before: Option<char>) -> String {
    let mut last = before;
    typed
        .chars()
        .map(|c| {
            let opening =
                last.is_none_or(|l| l.is_whitespace() || "([{\u{2014}\u{201c}\u{2018}".contains(l));
            let out = match (c, opening) {
                ('"', true) => '\u{201c}',
                ('"', false) => '\u{201d}',
                ('\'', true) => '\u{2018}',
                ('\'', false) => '\u{2019}',
                _ => c,
            };
            last = Some(out);
            out
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::curly;

    #[test]
    fn quotes_turn_the_way_they_are_used() {
        let typed = curly("\"It's\" ('so')", None);
        assert_eq!(typed, "\u{201c}It\u{2019}s\u{201d} (\u{2018}so\u{2019})");
        assert_eq!(curly("\"", Some('a')), "\u{201d}");
        assert_eq!(curly("\"", Some(' ')), "\u{201c}");
    }
}
