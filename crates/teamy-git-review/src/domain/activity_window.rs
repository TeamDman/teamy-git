use arbitrary::Arbitrary;
use arbitrary::Unstructured;
use chrono::DateTime;
use chrono::TimeDelta;
use chrono::Utc;
use eyre::bail;
use eyre::ensure;
use facet::Facet;
use std::fmt;
use std::str::FromStr;
use std::time::Duration;

const SECONDS_PER_MINUTE: u64 = 60;
const SECONDS_PER_HOUR: u64 = 60 * SECONDS_PER_MINUTE;
const SECONDS_PER_DAY: u64 = 24 * SECONDS_PER_HOUR;
const SECONDS_PER_WEEK: u64 = 7 * SECONDS_PER_DAY;

/// Validated positive duration window used to filter recent repository activity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Facet)]
#[facet(opaque, proxy = String)]
pub struct ActivityWindow {
    duration: Duration,
}

impl ActivityWindow {
    /// Default lookback window in hours (`48h`).
    pub const DEFAULT_HOURS: u64 = 48;

    /// Construct a validated positive activity window from a [`Duration`].
    ///
    /// # Errors
    /// Returns an error if the duration is zero or exceeds the representable timestamp range.
    pub fn from_duration(duration: Duration) -> eyre::Result<Self> {
        ensure!(
            !duration.is_zero(),
            "activity window must be greater than zero"
        );
        ensure!(
            TimeDelta::from_std(duration).is_ok(),
            "activity window exceeds supported duration range"
        );
        Ok(Self { duration })
    }

    /// Construct an activity window measured in whole hours.
    ///
    /// # Errors
    /// Returns an error if `hours` is zero or overflows.
    pub fn from_hours(hours: u64) -> eyre::Result<Self> {
        let secs = hours
            .checked_mul(SECONDS_PER_HOUR)
            .ok_or_else(|| eyre::eyre!("activity window duration overflowed"))?;
        Self::from_duration(Duration::from_secs(secs))
    }

    /// Construct an activity window measured in whole days.
    ///
    /// # Errors
    /// Returns an error if `days` is zero or overflows.
    pub fn from_days(days: u64) -> eyre::Result<Self> {
        let secs = days
            .checked_mul(SECONDS_PER_DAY)
            .ok_or_else(|| eyre::eyre!("activity window duration overflowed"))?;
        Self::from_duration(Duration::from_secs(secs))
    }

    /// Parse a human duration string such as `30m`, `24h`, `48h`, `7d`, `2w`, or `1d12h`.
    ///
    /// # Errors
    /// Returns an error for empty inputs, negative numbers, zero durations, unknown units,
    /// or duration overflow.
    pub fn parse(raw: &str) -> eyre::Result<Self> {
        let trimmed = raw.trim();
        ensure!(
            !trimmed.is_empty(),
            "activity window must not be empty (expected e.g. `48h`, `7d`, `2w`, `30m`)"
        );

        let bytes = trimmed.as_bytes();
        let mut cursor = 0usize;
        let mut total_secs = 0u64;
        let mut parsed_parts = 0usize;

        while cursor < bytes.len() {
            while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
                cursor += 1;
            }
            if cursor >= bytes.len() {
                break;
            }

            let num_start = cursor;
            while cursor < bytes.len() && bytes[cursor].is_ascii_digit() {
                cursor += 1;
            }
            if cursor == num_start {
                bail!(
                    "invalid activity window `{raw}`: expected a positive duration such as `48h`, `7d`, `2w`, or `30m`"
                );
            }
            let quantity: u64 = trimmed[num_start..cursor]
                .parse()
                .map_err(|error| eyre::eyre!("activity window `{raw}` is too large: {error}"))?;

            while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
                cursor += 1;
            }
            let unit_start = cursor;
            while cursor < bytes.len() && bytes[cursor].is_ascii_alphabetic() {
                cursor += 1;
            }
            if cursor == unit_start {
                bail!(
                    "invalid activity window `{raw}`: missing unit (use `s`, `m`, `h`, `d`, or `w`)"
                );
            }
            let unit = &trimmed[unit_start..cursor];
            let multiplier = match unit.to_ascii_lowercase().as_str() {
                "s" | "sec" | "secs" | "second" | "seconds" => 1,
                "m" | "min" | "mins" | "minute" | "minutes" => SECONDS_PER_MINUTE,
                "h" | "hr" | "hrs" | "hour" | "hours" => SECONDS_PER_HOUR,
                "d" | "day" | "days" => SECONDS_PER_DAY,
                "w" | "wk" | "wks" | "week" | "weeks" => SECONDS_PER_WEEK,
                other => {
                    bail!(
                        "unknown duration unit `{other}` in `{raw}` (supported: `s`, `m`, `h`, `d`, `w`)"
                    );
                }
            };

            let part_secs = quantity
                .checked_mul(multiplier)
                .ok_or_else(|| eyre::eyre!("activity window `{raw}` overflowed"))?;
            total_secs = total_secs
                .checked_add(part_secs)
                .ok_or_else(|| eyre::eyre!("activity window `{raw}` overflowed"))?;
            parsed_parts += 1;
        }

        ensure!(
            parsed_parts > 0,
            "invalid activity window `{raw}`: expected a positive duration such as `48h` or `7d`"
        );
        Self::from_duration(Duration::from_secs(total_secs))
    }

    /// Return the validated positive duration.
    #[must_use]
    pub const fn as_duration(&self) -> Duration {
        self.duration
    }

    /// Compute the inclusive UTC cutoff timestamp strictly preceding `now` by this window.
    ///
    /// # Errors
    /// Returns an error if subtracting this window underflows the UTC timestamp range.
    pub fn cutoff_before(&self, now: DateTime<Utc>) -> eyre::Result<DateTime<Utc>> {
        let delta = TimeDelta::from_std(self.duration).map_err(|error| {
            eyre::eyre!("activity window exceeds supported timestamp range: {error}")
        })?;
        now.checked_sub_signed(delta)
            .ok_or_else(|| eyre::eyre!("activity window cutoff precedes supported timestamp range"))
    }
}

impl Default for ActivityWindow {
    fn default() -> Self {
        Self {
            duration: Duration::from_secs(Self::DEFAULT_HOURS * SECONDS_PER_HOUR),
        }
    }
}

impl fmt::Display for ActivityWindow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut remaining = self.duration.as_secs();
        if remaining.is_multiple_of(SECONDS_PER_WEEK) && remaining >= SECONDS_PER_WEEK {
            return write!(f, "{}w", remaining / SECONDS_PER_WEEK);
        }
        if remaining.is_multiple_of(SECONDS_PER_DAY) && remaining >= SECONDS_PER_DAY {
            let days = remaining / SECONDS_PER_DAY;
            // Preserve the conventional `48h` spelling for 2 days.
            if days == 2 {
                return f.write_str("48h");
            }
            return write!(f, "{days}d");
        }
        if remaining.is_multiple_of(SECONDS_PER_HOUR) && remaining >= SECONDS_PER_HOUR {
            return write!(f, "{}h", remaining / SECONDS_PER_HOUR);
        }
        if remaining.is_multiple_of(SECONDS_PER_MINUTE) && remaining >= SECONDS_PER_MINUTE {
            return write!(f, "{}m", remaining / SECONDS_PER_MINUTE);
        }

        let units = [
            (SECONDS_PER_WEEK, "w"),
            (SECONDS_PER_DAY, "d"),
            (SECONDS_PER_HOUR, "h"),
            (SECONDS_PER_MINUTE, "m"),
            (1, "s"),
        ];
        for (size, suffix) in units {
            let count = remaining / size;
            if count > 0 {
                write!(f, "{count}{suffix}")?;
                remaining %= size;
            }
        }
        Ok(())
    }
}

impl FromStr for ActivityWindow {
    type Err = eyre::Report;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

impl From<&ActivityWindow> for String {
    fn from(window: &ActivityWindow) -> Self {
        window.to_string()
    }
}

impl TryFrom<String> for ActivityWindow {
    type Error = String;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(&value).map_err(|error| error.to_string())
    }
}

impl<'a> Arbitrary<'a> for ActivityWindow {
    fn arbitrary(u: &mut Unstructured<'a>) -> arbitrary::Result<Self> {
        let choices = [
            Duration::from_secs(30 * SECONDS_PER_MINUTE),
            Duration::from_secs(24 * SECONDS_PER_HOUR),
            Duration::from_secs(48 * SECONDS_PER_HOUR),
            Duration::from_secs(7 * SECONDS_PER_DAY),
            Duration::from_secs(14 * SECONDS_PER_DAY),
            Duration::from_secs(30 * SECONDS_PER_DAY),
        ];
        let duration = *u.choose(&choices)?;
        Ok(Self { duration })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_common_and_compound_durations() {
        assert_eq!(
            ActivityWindow::parse("30m").unwrap().as_duration(),
            Duration::from_mins(30)
        );
        assert_eq!(
            ActivityWindow::parse("24h").unwrap().as_duration(),
            Duration::from_hours(24)
        );
        assert_eq!(
            ActivityWindow::parse("48h").unwrap().as_duration(),
            Duration::from_hours(48)
        );
        assert_eq!(
            ActivityWindow::parse("7d").unwrap().as_duration(),
            Duration::from_hours(7 * 24)
        );
        assert_eq!(
            ActivityWindow::parse("2w").unwrap().as_duration(),
            Duration::from_hours(14 * 24)
        );
        assert_eq!(
            ActivityWindow::parse("1d 12h").unwrap().as_duration(),
            Duration::from_hours(36)
        );
        assert_eq!(
            ActivityWindow::parse("90secs").unwrap().as_duration(),
            Duration::from_secs(90)
        );
        assert_eq!(ActivityWindow::default().to_string(), "48h");
        assert_eq!(ActivityWindow::parse("2w").unwrap().to_string(), "2w");
        assert_eq!(ActivityWindow::parse("7d").unwrap().to_string(), "1w");
        assert_eq!(ActivityWindow::parse("30d").unwrap().to_string(), "30d");
        assert_eq!(ActivityWindow::parse("1d12h").unwrap().to_string(), "36h");
    }

    #[test]
    fn rejects_invalid_and_zero_durations() {
        for bad in ["", "   ", "0s", "0h", "-5h", "48", "7x", "abc", "12h 30"] {
            let _ =
                ActivityWindow::parse(bad).expect_err(&format!("expected `{bad}` to be rejected"));
        }
    }

    #[test]
    fn json_round_trip_validates_through_proxy() {
        let window = ActivityWindow::parse("2w").unwrap();
        let encoded = facet_json::to_string(&window).unwrap();
        assert_eq!(encoded, "\"2w\"");
        let decoded: ActivityWindow = facet_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, window);
        let _ = facet_json::from_str::<ActivityWindow>("\"0h\"").unwrap_err();
    }
}
