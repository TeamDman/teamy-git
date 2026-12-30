use super::StarTime;
use super::StarUser;

/// Parsed once before reading storage or attempting a refresh.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StarQuery {
    pub(super) user: Option<StarUser>,
    pub(super) since: Option<StarTime>,
}

impl StarQuery {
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
