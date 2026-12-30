//! The facts people type into File Info: title, author, description,
//! keywords and copyright. They are read from a picture's XMP, or else its
//! IPTC records or EXIF, and written to the first two.

use super::contact::{element, escaped};
use super::exif;
use crate::doc::Metadata;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    pub title: String,
    pub author: String,
    pub description: String,
    pub keywords: Vec<String>,
    pub copyright: String,
}

fn plain(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// The entries of the list in the element `name`.
fn entries(xmp: &str, name: &str) -> Vec<String> {
    let Some(mut rest) = element(xmp, name) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    while let Some(item) = element(rest, "rdf:li") {
        let from = item.find('>').map_or(item.len(), |i| i + 1);
        let to = item.rfind("</").unwrap_or(from).max(from);
        out.push(plain(item[from..to].trim()));
        let at = item.as_ptr() as usize - rest.as_ptr() as usize;
        rest = &rest[at + item.len()..];
    }
    out
}

/// Every IPTC record as its two numbers and its bytes.
fn records(iptc: &[u8]) -> Vec<((u8, u8), &[u8])> {
    let (mut out, mut at) = (Vec::new(), 0);
    while let Some([0x1c, set, tag, a, b]) = iptc.get(at..at + 5) {
        let length = usize::from(u16::from_be_bytes([*a, *b]));
        let Some(data) = iptc.get(at + 5..at + 5 + length) else {
            break;
        };
        out.push(((*set, *tag), data));
        at += 5 + length;
    }
    out
}

/// Which records of the application set hold the facts.
const TITLE: u8 = 5;
const KEYWORD: u8 = 25;
const AUTHOR: u8 = 80;
const COPYRIGHT: u8 = 116;
const CAPTION: u8 = 120;

impl Facts {
    pub fn read(meta: &Metadata) -> Self {
        let xmp = String::from_utf8_lossy(&meta.xmp);
        let first = |name| entries(&xmp, name).into_iter().next().unwrap_or_default();
        let mut out = Self {
            title: first("dc:title"),
            author: entries(&xmp, "dc:creator").join("; "),
            description: first("dc:description"),
            keywords: entries(&xmp, "dc:subject"),
            copyright: first("dc:rights"),
        };
        for ((set, tag), data) in records(&meta.iptc) {
            let text = || String::from_utf8_lossy(data).trim().to_owned();
            match (set, tag) {
                (2, TITLE) if out.title.is_empty() => out.title = text(),
                (2, AUTHOR) if out.author.is_empty() => out.author = text(),
                (2, CAPTION) if out.description.is_empty() => out.description = text(),
                (2, COPYRIGHT) if out.copyright.is_empty() => out.copyright = text(),
                (2, KEYWORD) if element(&xmp, "dc:subject").is_none() => out.keywords.push(text()),
                _ => {}
            }
        }
        for (name, value) in exif::summary(&meta.exif) {
            match name {
                "Artist" if out.author.is_empty() => out.author = value,
                "Copyright" if out.copyright.is_empty() => out.copyright = value,
                _ => {}
            }
        }
        out
    }

    /// Puts the facts into `meta`, leaving everything else in it alone.
    pub fn write(&self, meta: &mut Metadata) {
        meta.xmp = self
            .xmp_with(&String::from_utf8_lossy(&meta.xmp))
            .into_bytes();
        meta.iptc = self.iptc_with(&meta.iptc);
    }

    fn xmp_with(&self, old: &str) -> String {
        let mut text = old.to_owned();
        for name in [
            "dc:title",
            "dc:creator",
            "dc:description",
            "dc:subject",
            "dc:rights",
        ] {
            while let Some(part) = element(&text, name).map(str::to_owned) {
                text = text.replacen(&part, "", 1);
            }
        }
        let mut body = String::new();
        let language = " xml:lang=\"x-default\"";
        let mut add = |name: &str, list: &str, extra: &str, items: &[String]| {
            let items: Vec<_> = items.iter().filter(|i| !i.trim().is_empty()).collect();
            if !items.is_empty() {
                let rows: String = items
                    .iter()
                    .map(|i| format!("<rdf:li{extra}>{}</rdf:li>", escaped(i.trim())))
                    .collect();
                body.push_str(&format!("<{name}><rdf:{list}>{rows}</rdf:{list}></{name}>"));
            }
        };
        let authors: Vec<_> = self.author.split(';').map(str::to_owned).collect();
        add(
            "dc:title",
            "Alt",
            language,
            std::slice::from_ref(&self.title),
        );
        add("dc:creator", "Seq", "", &authors);
        add(
            "dc:description",
            "Alt",
            language,
            std::slice::from_ref(&self.description),
        );
        add("dc:subject", "Bag", "", &self.keywords);
        add(
            "dc:rights",
            "Alt",
            language,
            std::slice::from_ref(&self.copyright),
        );
        let own = format!(
            "<rdf:Description rdf:about=\"\" \
             xmlns:dc=\"http://purl.org/dc/elements/1.1/\">{body}</rdf:Description>"
        );
        match text.rfind("</rdf:RDF>") {
            Some(at) => {
                text.insert_str(at, &own);
                text
            }
            None => format!(
                "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\
                 <x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\
                 <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\
                 {own}</rdf:RDF></x:xmpmeta><?xpacket end=\"w\"?>"
            ),
        }
    }

    /// The old records without those of the facts, then the new ones.
    fn iptc_with(&self, old: &[u8]) -> Vec<u8> {
        let ours = [TITLE, KEYWORD, AUTHOR, COPYRIGHT, CAPTION];
        let mut out = Vec::new();
        let mut put = |set: u8, tag: u8, data: &[u8]| {
            let data = &data[..data.len().min(0x7fff)];
            out.extend([0x1c, set, tag]);
            out.extend((data.len() as u16).to_be_bytes());
            out.extend(data);
        };
        // Says that the text is UTF-8.
        put(1, 90, b"\x1b%G");
        for ((set, tag), data) in records(old) {
            if (set, tag) != (1, 90) && !(set == 2 && ours.contains(&tag)) {
                put(set, tag, data);
            }
        }
        for (tag, text) in [
            (TITLE, &self.title),
            (AUTHOR, &self.author),
            (COPYRIGHT, &self.copyright),
            (CAPTION, &self.description),
        ] {
            if !text.trim().is_empty() {
                put(2, tag, text.trim().as_bytes());
            }
        }
        for word in self.keywords.iter().filter(|w| !w.trim().is_empty()) {
            put(2, KEYWORD, word.trim().as_bytes());
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed() -> Facts {
        Facts {
            title: "Boats & <masts>".into(),
            author: "Ann; Bob".into(),
            description: "Évora".into(),
            keywords: vec!["sea".into(), "sky".into()],
            copyright: "© 2026".into(),
        }
    }

    #[test]
    fn facts_come_back_as_typed() {
        let mut meta = Metadata::default();
        typed().write(&mut meta);
        assert_eq!(Facts::read(&meta), typed());
        meta.xmp.clear();
        assert_eq!(Facts::read(&meta), typed());
    }

    #[test]
    fn the_rest_of_a_packet_stays() {
        let mut meta = Metadata {
            xmp: b"<rdf:RDF><rdf:Description><dc:title><rdf:Alt><rdf:li>Old</rdf:li></rdf:Alt>\
                  </dc:title><xmp:Rating>4</xmp:Rating></rdf:Description></rdf:RDF>"
                .to_vec(),
            iptc: b"\x1c\x02\x05\x00\x03Old\x1c\x02\x5a\x00\x04Rome".to_vec(),
            ..Metadata::default()
        };
        typed().write(&mut meta);
        let text = String::from_utf8_lossy(&meta.xmp).into_owned();
        assert!(text.contains("<xmp:Rating>4<") && !text.contains("Old"));
        assert_eq!(Facts::read(&meta), typed());
        assert!(records(&meta.iptc).contains(&((2, 0x5a), b"Rome".as_slice())));
    }
}
