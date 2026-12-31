use super::StarTime;
use super::StarUser;

/// Parsed once before reading storage or attempting a refresh.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StarQuery {
    pub(super) user: Option<StarUser>,
    pub(super) since: Option<StarTime>,
}

impl StarQuery {
    #[must_use]
    pub fn user(&self) -> Option<&StarUser> {
        self.user.as_ref()
    }

    #[must_use]
    pub fn since(&self) -> Option<StarTime> {
        self.since
    }

    /// # Errors
    /// Rejects malformed usernames, timestamps and durations.
    pub fn new(user: Option<&str>, since: Option<&str>) -> eyre::Result<Self> {
        let now = StarTime::now();
        Ok(Self {
            user: user.map(StarUser::parse).transpose()?,
            since: since.map(|s| StarTime::cutoff(s, now)).transpose()?,
        })
    }
}
