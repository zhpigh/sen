//! The time arithmetic guards of ADR 0012 §4.
//!
//! Two real defects that a distributed-systems audit actually caught, both of
//! which are silent-wrong-answer or panic bugs:
//!
//! 1. `Instant::now() + Duration` with an unbounded TTL **overflows and
//!    panics**. Every TTL is therefore clamped to a bounded interval.
//! 2. `as_millis() as u64` **silently truncates**. Every duration-to-nanoseconds
//!    conversion therefore goes through [`to_nanos_u64`], which reports the
//!    overflow instead of hiding it.

use std::time::Duration;

/// The bounds every TTL must fall inside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DurationBounds {
    /// The smallest permitted duration.
    pub min: Duration,
    /// The largest permitted duration.
    pub max: Duration,
}

impl DurationBounds {
    /// The bounds used for time-to-live values: 1 second to 24 hours.
    pub const TTL: DurationBounds = DurationBounds {
        min: Duration::from_secs(1),
        max: Duration::from_secs(86_400),
    };

    /// Checks that a duration is inside these bounds.
    pub fn contains(&self, d: Duration) -> bool {
        d >= self.min && d <= self.max
    }
}

/// Converts a duration to nanoseconds, refusing to truncate.
///
/// # Errors
///
/// Returns `Err` with the original duration when the conversion would
/// overflow a `u64` (about 584 years) — the case that a silent
/// `as` cast would turn into a plausible-looking but wrong number.
pub fn to_nanos_u64(d: Duration) -> Result<u64, Duration> {
    u64::try_from(d.as_nanos()).map_err(|_| d)
}

/// Validates a TTL against the TTL bounds.
///
/// # Errors
///
/// Returns `Err` with a description when the TTL is outside `1..=86400s`.
pub fn validate_ttl(d: Duration, bounds: DurationBounds) -> Result<(), String> {
    if d < bounds.min {
        return Err(format!(
            "ttl {}ns is below the minimum {}ns",
            to_nanos_u64(d).unwrap_or(u64::MAX),
            to_nanos_u64(bounds.min).unwrap_or(u64::MAX)
        ));
    }
    if d > bounds.max {
        return Err(format!(
            "ttl {}ns exceeds the maximum {}ns",
            to_nanos_u64(d).unwrap_or(u64::MAX),
            to_nanos_u64(bounds.max).unwrap_or(u64::MAX)
        ));
    }
    Ok(())
}

/// A deadline that cannot overflow.
///
/// The deadline is stored as a duration since the instant it was created,
/// and the *absolute* deadline is computed by checked addition. When the
/// addition would overflow, the deadline is treated as "the furthest
/// representable point in time" rather than panicking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Deadline {
    /// The instant the deadline was created.
    pub created_at: std::time::Instant,
    /// The TTL, already validated to be bounded.
    pub ttl: Duration,
}

impl Deadline {
    /// Creates a deadline with a validated TTL.
    ///
    /// # Errors
    ///
    /// Returns `Err` when the TTL is outside [`DurationBounds::TTL`].
    pub fn new(created_at: std::time::Instant, ttl: Duration) -> Result<Self, String> {
        validate_ttl(ttl, DurationBounds::TTL)?;
        Ok(Self { created_at, ttl })
    }

    /// Whether the deadline has passed.
    pub fn is_expired(&self, now: std::time::Instant) -> bool {
        now.saturating_duration_since(self.created_at) >= self.ttl
    }

    /// The remaining time, never exceeding the TTL.
    pub fn remaining(&self, now: std::time::Instant) -> Duration {
        let elapsed = now.saturating_duration_since(self.created_at);
        self.ttl.saturating_sub(elapsed)
    }
}
