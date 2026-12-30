//! The settings records ("descriptors") a PSD is full of, written the way
//! Adobe's file format document has them.

use super::out::Out;

/// One value in a record.
#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    Bool(bool),
    Int(i32),
    Num(f64),
    /// A number with its unit: `#Pxl`, `#Prc`, `#Ang`, `#Pnt` or `#Rsl`.
    Unit(&'static [u8; 4], f64),
    /// One of a named set of choices.
    Pick(&'static str, String),
    Text(String),
    /// Bytes as they are.
    Raw(Vec<u8>),
    Obj(Desc),
    List(Vec<Val>),
    /// Which channel a setting is about, as Curves in a smart filter has it.
    Channel(&'static str),
    /// Many points at once: their class, and a row of numbers for each key.
    Points(&'static str, Vec<(&'static str, Vec<f64>)>),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Desc {
    pub name: String,
    pub class: String,
    pub items: Vec<(String, Val)>,
}

impl Desc {
    pub fn new(class: &str) -> Self {
        Self {
            class: class.to_owned(),
            ..Self::default()
        }
    }

    pub fn named(class: &str, name: &str) -> Self {
        Self {
            name: name.to_owned(),
            ..Self::new(class)
        }
    }

    #[must_use]
    pub fn with(mut self, key: &str, value: Val) -> Self {
        self.items.push((key.to_owned(), value));
        self
    }

    #[must_use]
    pub fn maybe(self, key: &str, value: Option<Val>) -> Self {
        match value {
            Some(v) => self.with(key, v),
            None => self,
        }
    }

    pub fn write(&self, out: &mut Out) {
        out.unicode(&self.name);
        key(out, &self.class);
        out.u32(self.items.len() as u32);
        for (name, value) in &self.items {
            key(out, name);
            value.write(out);
        }
    }

    /// The record behind its version number, as blocks keep it.
    pub fn block(&self) -> Vec<u8> {
        let mut out = Out::default();
        out.u32(16);
        self.write(&mut out);
        out.pad(0, 4);
        out.bytes
    }
}

/// A key of four letters goes without its length.
fn key(out: &mut Out, name: &str) {
    let four = name.len() == 4;
    out.u32(if four { 0 } else { name.len() as u32 });
    out.put(name.as_bytes());
}

impl Val {
    pub fn pick(kind: &'static str, choice: &str) -> Self {
        Self::Pick(kind, choice.to_owned())
    }

    pub fn px(v: f32) -> Self {
        Self::Unit(b"#Pxl", f64::from(v))
    }

    pub fn percent(v: f32) -> Self {
        Self::Unit(b"#Prc", f64::from(v))
    }

    pub fn angle(v: f32) -> Self {
        Self::Unit(b"#Ang", f64::from(v))
    }

    pub fn text(v: &str) -> Self {
        Self::Text(v.to_owned())
    }

    pub fn list(items: impl IntoIterator<Item = Desc>) -> Self {
        Self::List(items.into_iter().map(Self::Obj).collect())
    }

    /// A place, across and down.
    pub fn point(class: &str, x: f64, y: f64) -> Self {
        let d = Desc::new(class);
        Self::Obj(d.with("Hrzn", Self::Num(x)).with("Vrtc", Self::Num(y)))
    }

    fn write(&self, out: &mut Out) {
        match self {
            Self::Bool(v) => {
                out.put(b"bool");
                out.u8(u8::from(*v));
            }
            Self::Int(v) => {
                out.put(b"long");
                out.i32(*v);
            }
            Self::Num(v) => {
                out.put(b"doub");
                out.f64(*v);
            }
            Self::Unit(unit, v) => {
                out.put(b"UntF");
                out.put(*unit);
                out.f64(*v);
            }
            Self::Pick(kind, choice) => {
                out.put(b"enum");
                key(out, kind);
                key(out, choice);
            }
            Self::Text(v) => {
                out.put(b"TEXT");
                out.unicode(v);
            }
            Self::Raw(bytes) => {
                out.put(b"tdta");
                out.u32(bytes.len() as u32);
                out.put(bytes);
            }
            Self::Obj(d) => {
                out.put(b"Objc");
                d.write(out);
            }
            Self::List(all) => {
                out.put(b"VlLs");
                out.u32(all.len() as u32);
                all.iter().for_each(|v| v.write(out));
            }
            Self::Channel(which) => {
                out.put(b"obj ");
                out.u32(1);
                out.put(b"Enmr");
                out.unicode("");
                for name in ["Chnl", "Chnl", which] {
                    key(out, name);
                }
            }
            Self::Points(class, rows) => {
                out.put(b"ObAr");
                out.u32(16);
                out.unicode("");
                key(out, class);
                out.u32(rows.len() as u32);
                for (name, values) in rows {
                    key(out, name);
                    out.put(b"UnFl#Pxl");
                    out.u32(values.len() as u32);
                    values.iter().for_each(|v| out.f64(*v));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::color::rgb;
    use super::*;
    use ag_psd::descriptor::{DescriptorValue, read_version_and_descriptor};
    use ag_psd::reader::PsdReader;

    #[test]
    fn another_reader_understands_what_is_written() {
        let d = Desc::named("Grdn", "Gradient")
            .with("Nm  ", Val::text("Sky"))
            .with("enab", Val::Bool(true))
            .with("strokeStyleLineWidth", Val::px(2.5))
            .with("Type", Val::pick("GrdT", "Rdl "))
            .with("Clr ", rgb([1, 2, 3, 255]))
            .with("Mtrx", Val::List(vec![Val::Int(-4), Val::Num(0.5)]))
            .with(
                "points",
                Val::Points("rationalPoint", vec![("Hrzn", vec![0.0, 9.0])]),
            );
        let bytes = d.block();
        assert_eq!(bytes.len() % 4, 0);
        let mut reader = PsdReader::new(&bytes, None, None);
        let read = read_version_and_descriptor(&mut reader).unwrap();
        assert!(matches!(read.get("Nm  "), Some(DescriptorValue::Text(t)) if t == "Sky"));
        assert!(matches!(
            read.get("enab"),
            Some(DescriptorValue::Boolean(true))
        ));
        let wide = read.get("strokeStyleLineWidth");
        assert!(matches!(wide, Some(DescriptorValue::UnitDouble(v)) if v.value == 2.5));
        assert!(matches!(read.get("Mtrx"), Some(DescriptorValue::List(l)) if l.len() == 2));
    }
}
