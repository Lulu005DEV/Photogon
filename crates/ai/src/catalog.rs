//! The models Photogon can use, and where their makers publish them.

/// What a model is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Model {
    Subject,
    Object,
    Fill,
}

/// One file of a model, as it lies on the net and on this computer.
#[derive(Debug, PartialEq, Eq)]
pub struct Part {
    pub name: &'static str,
    pub from: &'static str,
    pub size: u64,
    /// SHA-256 of the whole file.
    pub print: &'static str,
}

/// What people should know about a model before they download it.
#[derive(Debug)]
pub struct About {
    pub name: &'static str,
    /// Finishes "Used by …".
    pub used_by: &'static str,
    pub licence: &'static str,
    /// The page of its makers.
    pub page: &'static str,
    /// The most memory it takes while it works, in megabytes.
    pub memory: u32,
    pub parts: &'static [Part],
}

const SUBJECT: About = About {
    name: "BiRefNet lite",
    used_by: "Select Subject, Remove Background, Refine Hair and the Subject mask in Camera Raw",
    licence: "MIT",
    page: "https://github.com/ZhengPeng7/BiRefNet",
    memory: 2500,
    parts: &[Part {
        name: "birefnet-lite.onnx",
        from: "https://github.com/ZhengPeng7/BiRefNet/releases/download/v1/BiRefNet-general-bb_swin_v1_tiny-epoch_232.onnx",
        size: 224_005_088,
        print: "5600024376f572a557870a5eb0afb1e5961636bef4e1e22132025467d0f03333",
    }],
};

const OBJECT: About = About {
    name: "EfficientSAM",
    used_by: "Object Selection, its object finder, Select Sky, Sky Replacement and the Sky mask in Camera Raw",
    licence: "Apache 2.0",
    page: "https://github.com/yformer/EfficientSAM",
    memory: 550,
    parts: &[
        Part {
            name: "efficientsam-encoder.onnx",
            from: "https://raw.githubusercontent.com/yformer/EfficientSAM/d525f622e6f640acf5a0fc37c7ca1f243da5bde0/weights/efficient_sam_vitt_encoder.onnx",
            size: 24_799_761,
            print: "84ed466ffcc5c1f8d08409bc34a23bb364ab2c15e402cb12d4335a42be0e0951",
        },
        Part {
            name: "efficientsam-decoder.onnx",
            from: "https://raw.githubusercontent.com/yformer/EfficientSAM/d525f622e6f640acf5a0fc37c7ca1f243da5bde0/weights/efficient_sam_vitt_decoder.onnx",
            size: 16_565_728,
            print: "a62f8fa5ea080447c0689418d69e58f1e83e0b7adf9c142e2bd9bcc8045c0b11",
        },
    ],
};

const FILL: About = About {
    name: "LaMa",
    used_by: "the Remove tool, Edit > Fill > Content-Aware and Content-Aware Fill",
    licence: "Apache 2.0",
    page: "https://github.com/advimman/lama",
    memory: 700,
    parts: &[Part {
        name: "big-lama.pt",
        from: "https://github.com/Sanster/models/releases/download/add_big_lama/big-lama.pt",
        size: 205_669_692,
        print: "344c77bbcb158f17dd143070d1e789f38a66c04202311ae3a258ef66667a9ea9",
    }],
};

impl Model {
    pub const ALL: [Self; 3] = [Self::Subject, Self::Object, Self::Fill];

    pub fn about(self) -> &'static About {
        match self {
            Self::Subject => &SUBJECT,
            Self::Object => &OBJECT,
            Self::Fill => &FILL,
        }
    }

    /// The size of all its files.
    pub fn size(self) -> u64 {
        self.about().parts.iter().map(|p| p.size).sum()
    }

    /// The model with a file of this size, and which file it is. A file that
    /// someone saved by hand may have any name.
    pub fn with_file(size: u64) -> Option<(Self, &'static Part)> {
        Self::ALL.into_iter().find_map(|m| {
            let part = m.about().parts.iter().find(|p| p.size == size)?;
            Some((m, part))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_file_can_be_checked_and_told_apart() {
        for m in Model::ALL {
            for p in m.about().parts {
                assert!(p.from.starts_with("https://"), "{}", p.name);
                assert_eq!(p.print.len(), 64);
                assert!(p.print.chars().all(|c| c.is_ascii_hexdigit()));
                assert_eq!(Model::with_file(p.size), Some((m, p)));
            }
        }
    }
}
