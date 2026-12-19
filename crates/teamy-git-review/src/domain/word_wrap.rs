use arbitrary::Arbitrary;
use facet::Facet;

/// Word wrapping only affects display. Source coordinates stay unwrapped.
#[derive(Arbitrary, Clone, Copy, Debug, Default, Facet, PartialEq, Eq)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum WordWrap {
    #[default]
    Auto,
    On,
    Off,
}

impl WordWrap {
    #[must_use]
    pub const fn enabled(self, markdown: bool) -> bool {
        match self {
            Self::Auto => markdown,
            Self::On => true,
            Self::Off => false,
        }
    }
}
