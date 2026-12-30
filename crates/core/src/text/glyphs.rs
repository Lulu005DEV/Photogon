//! Which characters a font has, for the Glyphs panel.

use cosmic_text::fontdb;

use super::FontLibrary;

impl FontLibrary {
    /// Every character the family has a glyph for, in code point order. An
    /// empty name means the fallback family.
    pub fn covered(&mut self, family: &str) -> Vec<char> {
        let name = if family.is_empty() {
            self.fallback.clone().unwrap_or_default()
        } else {
            family.to_owned()
        };
        let face = {
            let db = self.system.db();
            let own: Vec<_> = db
                .faces()
                .filter(|f| f.families.iter().any(|n| n.0 == name))
                .collect();
            own.iter()
                .find(|f| f.weight == fontdb::Weight::NORMAL && f.style == fontdb::Style::Normal)
                .or_else(|| own.first())
                .map(|f| (f.id, f.weight))
        };
        let Some((id, weight)) = face else {
            return Vec::new();
        };
        let Some(font) = self.system.get_font(id, weight) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        font.as_swash().charmap().enumerate(|code, glyph| {
            if glyph != 0
                && let Some(c) = char::from_u32(code)
                && !c.is_control()
            {
                out.push(c);
            }
        });
        out.sort_unstable();
        out.dedup();
        out
    }
}

/// A named stretch of Unicode for the Glyphs panel's picker.
#[derive(Clone, Copy, Debug)]
pub struct Block {
    pub name: &'static str,
    pub from: u32,
    pub to: u32,
}

pub const BLOCKS: [Block; 14] = [
    Block {
        name: "Basic Latin",
        from: 0x20,
        to: 0x7E,
    },
    Block {
        name: "Latin-1 Supplement",
        from: 0xA0,
        to: 0xFF,
    },
    Block {
        name: "Latin Extended",
        from: 0x100,
        to: 0x24F,
    },
    Block {
        name: "Greek",
        from: 0x370,
        to: 0x3FF,
    },
    Block {
        name: "Cyrillic",
        from: 0x400,
        to: 0x4FF,
    },
    Block {
        name: "Punctuation",
        from: 0x2000,
        to: 0x206F,
    },
    Block {
        name: "Currency and marks",
        from: 0x20A0,
        to: 0x214F,
    },
    Block {
        name: "Arrows",
        from: 0x2190,
        to: 0x21FF,
    },
    Block {
        name: "Mathematics",
        from: 0x2200,
        to: 0x22FF,
    },
    Block {
        name: "Box and blocks",
        from: 0x2500,
        to: 0x259F,
    },
    Block {
        name: "Shapes and symbols",
        from: 0x25A0,
        to: 0x26FF,
    },
    Block {
        name: "Dingbats",
        from: 0x2700,
        to: 0x27BF,
    },
    Block {
        name: "Ligatures and forms",
        from: 0xFB00,
        to: 0xFB4F,
    },
    Block {
        name: "Emoji",
        from: 0x1F300,
        to: 0x1FAFF,
    },
];

impl Block {
    /// The characters of this block that `covered` has.
    pub fn pick(&self, covered: &[char]) -> Vec<char> {
        covered
            .iter()
            .copied()
            .filter(|&c| (self.from..=self.to).contains(&u32::from(c)))
            .collect()
    }
}
