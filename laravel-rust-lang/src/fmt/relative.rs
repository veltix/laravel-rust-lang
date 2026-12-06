use fixed_decimal::{Decimal, Sign};
use icu_experimental::relativetime::options::Numeric;
use icu_experimental::relativetime::{RelativeTimeFormatter, RelativeTimeFormatterOptions};
use icu_locale::{LanguageIdentifier, Locale};
use laravel::context::Context;
use laravel::time::Timestamp;
use writeable::Writeable;

use super::date::Instant;

const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;
const MONTH: u64 = 30 * DAY;
const YEAR: u64 = 365 * DAY;

/// How long ago `value` was, or how long until it comes, from [`laravel::now()`] in the current
/// locale: `"3 days ago"`, `"in 2 hours"`. Counts are whole and always numeric (`"1 day ago"`,
/// never `"yesterday"`), in the largest unit that fits: seconds under a minute, minutes under an
/// hour, hours under a day, days under 30 days, 30-day months under 12 of them, else 365-day
/// years (at least one). Zoned values are exact moments, whatever their zone. The present counts
/// as past: `"0 seconds ago"`. Civil values are read in `LANG_TIMEZONE`; a date is its midnight.
#[must_use]
pub fn for_humans(value: impl Instant) -> String {
    for_humans_in(&crate::locale(), value)
}

/// [`for_humans`] in `locale`.
#[must_use]
pub fn for_humans_in(locale: &str, value: impl Instant) -> String {
    let Some(then) = value.timestamp(&super::time_zone()) else {
        // A civil time skipped over by the time zone at the edge of the supported range.
        return super::datetime_in(locale, value, super::Style::Medium);
    };
    let seconds = then.duration_since(now()).as_secs();
    let elapsed = seconds.unsigned_abs();
    let (unit, count) = if elapsed < MINUTE {
        (Unit::Second, elapsed)
    } else if elapsed < HOUR {
        (Unit::Minute, elapsed / MINUTE)
    } else if elapsed < DAY {
        (Unit::Hour, elapsed / HOUR)
    } else if elapsed < MONTH {
        (Unit::Day, elapsed / DAY)
    } else if elapsed < 12 * MONTH {
        (Unit::Month, elapsed / MONTH)
    } else {
        (Unit::Year, (elapsed / YEAR).max(1))
    };
    let mut amount = Decimal::from(count);
    if seconds <= 0 {
        amount.sign = Sign::Negative;
    }
    let language = super::icu_language(locale);
    let formatter = super::cached(&FORMATTERS, (language.clone(), unit), || unit.formatter(&language));
    match formatter.as_ref() {
        Some(formatter) => formatter.format(amount).write_to_string().into_owned(),
        None => format!("{amount} {}", unit.symbol()),
    }
}

/// The application's clock, which tests can move; the system clock outside an application.
fn now() -> Timestamp {
    if Context::current().is_some() {
        laravel::now().timestamp()
    } else {
        Timestamp::now()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Unit {
    Second,
    Minute,
    Hour,
    Day,
    Month,
    Year,
}

thread_local! {
    static FORMATTERS: super::Formatters<(LanguageIdentifier, Unit), Option<RelativeTimeFormatter>> =
        Default::default();
}

impl Unit {
    /// Construction only fails without data, which compiled data always has.
    fn formatter(self, language: &LanguageIdentifier) -> Option<RelativeTimeFormatter> {
        let prefs = (&Locale::from(language.clone())).into();
        let options = RelativeTimeFormatterOptions::default().with_numeric(Numeric::Always);
        match self {
            Self::Second => RelativeTimeFormatter::try_new_long_second(prefs, options),
            Self::Minute => RelativeTimeFormatter::try_new_long_minute(prefs, options),
            Self::Hour => RelativeTimeFormatter::try_new_long_hour(prefs, options),
            Self::Day => RelativeTimeFormatter::try_new_long_day(prefs, options),
            Self::Month => RelativeTimeFormatter::try_new_long_month(prefs, options),
            Self::Year => RelativeTimeFormatter::try_new_long_year(prefs, options),
        }
        .ok()
    }

    fn symbol(self) -> &'static str {
        match self {
            Self::Second => "s",
            Self::Minute => "min",
            Self::Hour => "h",
            Self::Day => "d",
            Self::Month => "mo",
            Self::Year => "y",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_edges_of_time_never_panic() {
        assert!(for_humans_in("en", Timestamp::MIN).ends_with(" years ago"));
        assert!(for_humans_in("et", Timestamp::MAX).ends_with(" aasta pärast"));
        assert!(!for_humans_in("en", laravel::time::civil::Date::MAX).is_empty());
    }
}
