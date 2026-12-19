use core::fmt;
use facet::Facet;

#[derive(Clone, Debug, Facet, PartialEq, Eq, Copy, Hash, PartialOrd, Ord)]
#[facet(transparent)]
pub struct Revision(u64);

impl Revision {
    pub const INITIAL: Self = Self(1);
    /// # Errors
    /// Rejects zero.
    pub fn new(value: u64) -> eyre::Result<Self> {
        eyre::ensure!(value > 0, "revision must be positive");
        Ok(Self(value))
    }

    #[must_use]
    pub fn value(&self) -> u64 {
        self.0
    }

    /// # Errors
    /// Fails on overflow.
    pub fn next(&self) -> eyre::Result<Self> {
        self.0
            .checked_add(1)
            .map(Self)
            .ok_or_else(|| eyre::eyre!("revision overflow"))
    }
}

impl fmt::Display for Revision {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

#[test]
fn revision_limits() {
    let _ = Revision::new(0).unwrap_err();
    assert_eq!(Revision::INITIAL.next().unwrap().value(), 2);
    let _ = Revision::new(u64::MAX).unwrap().next().unwrap_err();
}
