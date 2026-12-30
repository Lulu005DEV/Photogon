//! Channels of Multichannel pictures.

use serde::{Deserialize, Serialize};

use crate::color::Rgba8;

/// The ink of a channel of a Multichannel picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SheetInk {
    pub color: Rgba8,
    /// How much it hides what lies below, 0 to 100.
    pub solidity: u8,
}

impl Default for SheetInk {
    fn default() -> Self {
        Self {
            color: [0, 0, 0, 255],
            solidity: 0,
        }
    }
}
