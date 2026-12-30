//! The part of a picture's metadata that says who made it and how to reach
//! them, for exports that leave the rest out.

use super::exif;
use crate::doc::Metadata;

/// Elements of XMP kept as they stand.
const KEPT: [&str; 6] = [
    "dc:creator",
    "dc:rights",
    "xmpRights:Marked",
    "xmpRights:WebStatement",
    "xmpRights:UsageTerms",
    "Iptc4xmpCore:CreatorContactInfo",
];

pub(super) fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The whole element called `name`, tags included.
pub(super) fn element<'a>(xmp: &'a str, name: &str) -> Option<&'a str> {
    let open = format!("<{name}");
    let from = xmp.match_indices(&open).map(|(i, _)| i).find(
        |i| matches!(xmp[i + open.len()..].chars().next(), Some(c) if " >/\n\r\t".contains(c)),
    )?;
    let rest = &xmp[from..];
    let end = rest.find('>')?;
    if rest[..end].ends_with('/') {
        return Some(&rest[..=end]);
    }
    let close = format!("</{name}>");
    let to = rest.find(&close)? + close.len();
    Some(&rest[..to])
}

/// An XMP packet with only the creator, copyright and contact details, from
/// the picture's XMP or else from its EXIF. Empty if there are none.
pub fn contact(meta: &Metadata) -> Vec<u8> {
    let xmp = String::from_utf8_lossy(&meta.xmp);
    let mut parts: Vec<String> = KEPT
        .iter()
        .filter_map(|n| element(&xmp, n))
        .map(String::from)
        .collect();
    if parts.is_empty() {
        for (name, value) in exif::summary(&meta.exif) {
            let value = escaped(value.trim());
            match name {
                "Artist" => parts.push(format!(
                    "<dc:creator><rdf:Seq><rdf:li>{value}</rdf:li></rdf:Seq></dc:creator>"
                )),
                "Copyright" => parts.push(format!(
                    "<dc:rights><rdf:Alt><rdf:li xml:lang=\"x-default\">{value}</rdf:li></rdf:Alt></dc:rights>"
                )),
                _ => {}
            }
        }
    }
    if parts.is_empty() {
        return Vec::new();
    }
    let body = parts.concat();
    format!(
        "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\
         <x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\
         <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\
         <rdf:Description rdf:about=\"\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" \
         xmlns:xmpRights=\"http://ns.adobe.com/xap/1.0/rights/\" \
         xmlns:Iptc4xmpCore=\"http://iptc.org/std/Iptc4xmpCore/1.0/xmlns/\">{body}\
         </rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end=\"w\"?>"
    )
    .into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_contact_elements_are_kept() {
        let xmp = "<rdf:Description><dc:creator><rdf:Seq><rdf:li>Ann</rdf:li></rdf:Seq></dc:creator>\
                   <xmp:Rating>5</xmp:Rating><dc:rights>(c)</dc:rights>\
                   <dc:creatorTool>no</dc:creatorTool></rdf:Description>";
        let meta = Metadata {
            xmp: xmp.as_bytes().to_vec(),
            ..Metadata::default()
        };
        let out = String::from_utf8(contact(&meta)).unwrap_or_default();
        assert!(out.contains("Ann") && out.contains("(c)"));
        assert!(!out.contains("Rating") && !out.contains("creatorTool"));
        assert!(contact(&Metadata::default()).is_empty());
    }
}
