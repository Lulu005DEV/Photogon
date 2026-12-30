//! What makes a PDF a PDF/X-4 (ISO 15930-7): the printing condition it is
//! for, dates, an identity, and XMP metadata that says so.

use std::time::{SystemTime, UNIX_EPOCH};

use pdf_writer::types::{OutputIntentSubtype, TrappingStatus};
use pdf_writer::writers::OutputIntent;
use pdf_writer::{Date, Filter, Pdf, Ref, TextStr};

use super::samples::deflate;
use crate::cms::{Profile, working};
use crate::doc::Document;
use crate::io::IoError;
use crate::mode::ColorMode;

/// The printing condition, as a profile.
pub struct Intent {
    profile: Profile,
    now: Moment,
}

impl Intent {
    /// A CMYK picture's own press, or the working one.
    pub fn of(doc: &Document) -> Result<Self, IoError> {
        let profile = match doc.info.mode {
            ColorMode::Cmyk => doc.press_profile(),
            _ => working().cmyk.clone(),
        };
        let none =
            || IoError::Unsupported("PDF/X-4 needs a CMYK profile, and there is none".into());
        Ok(Self {
            profile: profile.ok_or_else(none)?,
            now: Moment::now(),
        })
    }

    /// The name the condition is registered under, if it is known.
    fn registered(&self) -> Option<&'static str> {
        let shipped = Profile::press_cmyk().ok()?;
        (shipped.bytes() == self.profile.bytes()).then_some("FOGRA39")
    }

    pub fn write(&self, into: &mut OutputIntent, profile: Ref) {
        let name = self.profile.description();
        into.subtype(OutputIntentSubtype::PDFX);
        if let Some(known) = self.registered() {
            into.output_condition_identifier(TextStr(known));
            into.registry_name(TextStr("http://www.color.org"));
        } else {
            into.output_condition_identifier(TextStr("Custom"));
        }
        into.info(TextStr(&name));
        into.dest_output_profile(profile);
    }

    /// The profile, the dates and the metadata.
    pub fn finish(
        &self,
        pdf: &mut Pdf,
        [info, meta, profile]: [Ref; 3],
        doc: &Document,
    ) -> Result<(), IoError> {
        let packed = deflate(self.profile.bytes())?;
        pdf.icc_profile(profile, &packed)
            .n(4)
            .filter(Filter::FlateDecode);
        let what = format!("{}x{} {:?}", doc.width, doc.height, doc.active);
        let id = identity(&self.now, &what);
        let m = &self.now;
        let date = Date::new(m.year)
            .month(m.month)
            .day(m.day)
            .hour(m.hour)
            .minute(m.minute)
            .second(m.second)
            .utc_offset_hour(0)
            .utc_offset_minute(0);
        pdf.document_info(info)
            .title(TextStr("Picture"))
            .creator(TextStr("Photogon"))
            .producer(TextStr("Photogon"))
            .creation_date(date)
            .modified_date(date)
            .trapped(TrappingStatus::NotTrapped);
        pdf.metadata(meta, xmp(&self.now, &id).as_bytes());
        pdf.set_file_id((id.clone(), id));
        Ok(())
    }
}

/// A time as calendars have it, in UTC.
struct Moment {
    seconds: u64,
    nanos: u32,
    year: u16,
    month: u8,
    day: u8,
    hour: u8,
    minute: u8,
    second: u8,
}

impl Moment {
    fn now() -> Self {
        let since = SystemTime::now().duration_since(UNIX_EPOCH);
        let since = since.unwrap_or_default();
        Self::at(since.as_secs(), since.subsec_nanos())
    }

    /// Days counted from March 1 of year 0, so that leap days come last.
    fn at(seconds: u64, nanos: u32) -> Self {
        let days = seconds / 86_400 + 719_468;
        let (era, in_era) = (days / 146_097, days % 146_097);
        let year = (in_era - in_era / 1_460 + in_era / 36_524 - in_era / 146_096) / 365;
        let in_year = in_era - (365 * year + year / 4 - year / 100);
        let from_march = (5 * in_year + 2) / 153;
        let day = in_year - (153 * from_march + 2) / 5 + 1;
        let month = if from_march < 10 {
            from_march + 3
        } else {
            from_march - 9
        };
        let year = era * 400 + year + u64::from(month <= 2);
        let of_day = seconds % 86_400;
        Self {
            seconds,
            nanos,
            year: year as u16,
            month: month as u8,
            day: day as u8,
            hour: (of_day / 3_600) as u8,
            minute: (of_day / 60 % 60) as u8,
            second: (of_day % 60) as u8,
        }
    }
}

/// Sixteen bytes that no other file is likely to have (FNV-1a, twice).
fn identity(now: &Moment, what: &str) -> Vec<u8> {
    let time = [
        now.seconds.to_be_bytes(),
        u64::from(now.nanos).to_be_bytes(),
    ]
    .concat();
    let one = |start: u64| {
        let bytes = time.iter().chain(what.as_bytes());
        bytes.fold(start, |h, b| {
            (h ^ u64::from(*b)).wrapping_mul(0x0000_0100_0000_01b3)
        })
    };
    let halves = [0xcbf2_9ce4_8422_2325, 0x9e37_79b9_7f4a_7c15].map(one);
    halves.iter().flat_map(|h| h.to_be_bytes()).collect()
}

fn xmp(now: &Moment, id: &[u8]) -> String {
    let hex: String = id.iter().map(|b| format!("{b:02x}")).collect();
    let uuid = [
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..],
    ]
    .join("-");
    let date = format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        now.year, now.month, now.day, now.hour, now.minute, now.second
    );
    format!(
        r#"<?xpacket begin="{mark}" id="W5M0MpCehiHzreSzNTczkc9d"?>
<x:xmpmeta xmlns:x="adobe:ns:meta/">
 <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
  <rdf:Description rdf:about=""
    xmlns:dc="http://purl.org/dc/elements/1.1/"
    xmlns:xmp="http://ns.adobe.com/xap/1.0/"
    xmlns:xmpMM="http://ns.adobe.com/xap/1.0/mm/"
    xmlns:pdf="http://ns.adobe.com/pdf/1.3/"
    xmlns:pdfxid="http://www.npes.org/pdfx/ns/id/">
   <dc:format>application/pdf</dc:format>
   <dc:title><rdf:Alt><rdf:li xml:lang="x-default">Picture</rdf:li></rdf:Alt></dc:title>
   <xmp:CreatorTool>Photogon</xmp:CreatorTool>
   <xmp:CreateDate>{date}</xmp:CreateDate>
   <xmp:ModifyDate>{date}</xmp:ModifyDate>
   <xmp:MetadataDate>{date}</xmp:MetadataDate>
   <xmpMM:DocumentID>uuid:{uuid}</xmpMM:DocumentID>
   <xmpMM:VersionID>1</xmpMM:VersionID>
   <xmpMM:RenditionClass>default</xmpMM:RenditionClass>
   <pdf:Producer>Photogon</pdf:Producer>
   <pdf:Trapped>False</pdf:Trapped>
   <pdfxid:GTS_PDFXVersion>PDF/X-4</pdfxid:GTS_PDFXVersion>
  </rdf:Description>
 </rdf:RDF>
</x:xmpmeta>
<?xpacket end="w"?>"#,
        mark = '\u{feff}'
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_become_dates() {
        let date = |s| {
            let m = Moment::at(s, 0);
            (m.year, m.month, m.day, m.hour, m.minute, m.second)
        };
        assert_eq!(date(0), (1970, 1, 1, 0, 0, 0));
        assert_eq!(date(951_782_400), (2000, 2, 29, 0, 0, 0));
        assert_eq!(date(1_798_113_599), (2026, 12, 24, 11, 59, 59));
    }
}
