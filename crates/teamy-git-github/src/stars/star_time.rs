use chrono::DateTime;
use chrono::Datelike;
use chrono::SecondsFormat;
use chrono::TimeDelta;
use chrono::Utc;
use eyre::Context;
use eyre::ensure;
use eyre::eyre;
use facet::Facet;
use std::fmt;

/// Compare instants, including fractional seconds. The wire proxy avoids
/// rounding a duration cutoff to whole seconds when recording a receipt.
#[derive(Clone, Copy, Debug, Facet, PartialEq, Eq, PartialOrd, Ord)]
#[facet(opaque, proxy = String)]
pub struct StarTime(DateTime<Utc>);

impl StarTime {
    #[must_use]
    pub fn now() -> Self {
        Self(Utc::now())
    }

    pub(super) fn unix(self) -> u64 {
        u64::try_from(self.0.timestamp()).unwrap_or_default()
    }

    pub(super) fn resume_deadline(self) -> Self {
        Self(self.0 + TimeDelta::hours(2))
    }

    /// # Errors
    /// Accepts an absolute RFC 3339 timestamp or a nonnegative human duration.
    pub fn cutoff(raw: &str, now: Self) -> eyre::Result<Self> {
        if let Ok(when) = Self::try_from(raw.to_owned()) {
            return Ok(when);
        }
        let duration = humantime::parse_duration(raw)
            .wrap_err("Use a duration such as 24h or an RFC 3339 timestamp for --since")?;
        let delta = TimeDelta::from_std(duration).wrap_err("Duration too large")?;
        let result = now
            .0
            .checked_sub_signed(delta)
            .ok_or_else(|| eyre!("Duration too large"))?;
        ensure!(result.year() >= 0, "Duration too large");
        Ok(Self(result))
    }
}

impl TryFrom<String> for StarTime {
    type Error = String;

    fn try_from(raw: String) -> Result<Self, Self::Error> {
        let value = DateTime::parse_from_rfc3339(&raw)
            .map_err(|e| format!("Expected an RFC 3339 timestamp ({e})"))?
            .to_utc();
        if !(0..=9999).contains(&value.year()) {
            return Err("Timestamp outside supported UTC range".to_owned());
        }
        Ok(Self(value))
    }
}

impl From<&StarTime> for String {
    fn from(value: &StarTime) -> Self {
        value.0.to_rfc3339_opts(SecondsFormat::AutoSi, true)
    }
}

impl fmt::Display for StarTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&String::from(self))
    }
}
