//! The macro that turns the command lists into the `Command` enum. The names
//! it uses (`Key`, `KeyboardShortcut`, the modifier constants) come from
//! where it is used.

macro_rules! commands {
    ($($name:ident, $label:literal $(, $mods:ident + $key:ident)*;)+) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Command {
            $($name),+
        }

        impl Command {
            pub const ALL: &'static [Self] = &[$(Self::$name),+];

            pub fn label(self) -> &'static str {
                match self {
                    $(Self::$name => $label),+
                }
            }

            /// The first shortcut is the one shown in menus.
            pub fn shortcuts(self) -> &'static [KeyboardShortcut] {
                match self {
                    $(Self::$name => const {
                        &[$(KeyboardShortcut::new($mods, Key::$key)),*]
                    }),+
                }
            }
        }
    };
}
