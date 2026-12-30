//! Tags and their attributes, as text.

/// The first description: where its tag begins and ends.
pub(super) fn tag(text: &str) -> Option<(usize, usize)> {
    let from = text.find("<rdf:Description")?;
    let mut quote = None;
    for (i, c) in text[from..].char_indices() {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), c) if c == q => quote = None,
            (None, '>') => return Some((from, from + i + 1)),
            _ => {}
        }
    }
    None
}

/// The attributes in a tag.
pub(super) fn attributes(tag: &str) -> Vec<(&str, &str)> {
    let mut out = Vec::new();
    let mut rest = tag;
    while let Some(eq) = rest.find('=') {
        let name = rest[..eq].split_whitespace().last().unwrap_or("");
        let after = rest[eq + 1..].trim_start();
        let Some(quote) = after.chars().next().filter(|c| matches!(c, '"' | '\'')) else {
            break;
        };
        let Some(end) = after[1..].find(quote) else {
            break;
        };
        out.push((name, &after[1..=end]));
        rest = &after[end + 2..];
    }
    out
}

pub(super) fn escaped(v: &str) -> String {
    let v = v.replace('&', "&amp;").replace('<', "&lt;");
    v.replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\n', "&#10;")
}

pub(super) fn plain(v: &str) -> String {
    let v = v
        .replace("&quot;", "\"")
        .replace("&lt;", "<")
        .replace("&#10;", "\n");
    v.replace("&gt;", ">")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}
