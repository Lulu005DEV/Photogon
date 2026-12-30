//! The list of icons, put together from the artwork files beside this one.

use super::NIB;
use super::Prim::{
    self, Blob, Curve, DashRing, Dashes, Disc, Dot, Drop, Half, Lens, Line, Loop, Pill, Ring, Solid,
};

macro_rules! icons {
    ($($name:ident: [$($prim:expr),+ $(,)?]),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Icon {
            $($name),+
        }

        impl Icon {
            pub const ALL: &'static [Self] = &[$(Self::$name),+];

            pub fn prims(self) -> &'static [Prim] {
                match self {
                    $(Self::$name => const { &[$($prim),+] }),+
                }
            }
        }
    };
}

tool_icons! {}
