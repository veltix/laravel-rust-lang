use icu_calendar::Gregorian;
use icu_datetime::fieldsets::{T, YMD, YMDE, YMDET, YMDT};
use icu_datetime::input::{Date, DateTime, Time};
use icu_datetime::options::Length;
use icu_datetime::{FixedCalendarDateTimeFormatter, NoCalendarFormatter};
use icu_locale::{LanguageIdentifier, Locale};
use laravel::time::tz::TimeZone;
use laravel::time::{Timestamp, ZonedDateTime, civil};
use writeable::Writeable;

/// How much detail a date or time shows. The lengths are CLDR's, so the exact text is the
/// locale's: in `en`, the date of 6 December 2026 is `12/6/26` ([`Short`](Self::Short)),
/// `Dec 6, 2026` ([`Medium`](Self::Medium)), `December 6, 2026` ([`Long`](Self::Long)) and
/// `Sunday, December 6, 2026` ([`Full`](Self::Full)). Times show hours and minutes in the short
/// style and seconds too in the others; no style shows the time zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Style {
    Short,
    Medium,
    Long,
    /// The long style with the weekday.
    Full,
}

/// A point in time the date functions accept: a [`Timestamp`], shown in `LANG_TIMEZONE`
/// (UTC outside an application); a [`ZonedDateTime`], shown in its own time zone, except one in
/// UTC (as [`laravel::now()`] returns), which shows like a [`Timestamp`]; a
/// [`civil::DateTime`] or a [`civil::Date`], shown as written. A date has no time of day, so
/// [`time`] shows nothing for it and [`datetime`] shows the date alone. References to these
/// work too.
pub trait Instant: private::Sealed {}

pub(super) mod private {
    use super::{TimeZone, Timestamp, civil};

    pub trait Sealed {
        /// The wall-clock date and time to show, with times in `zone`.
        fn civil(&self, zone: &TimeZone) -> (civil::Date, Option<civil::Time>);

        /// The exact moment, reading civil values in `zone`; `None` when it doesn't exist.
        fn timestamp(&self, zone: &TimeZone) -> Option<Timestamp>;
    }
}

impl private::Sealed for Timestamp {
    fn civil(&self, zone: &TimeZone) -> (civil::Date, Option<civil::Time>) {
        let shown = self.to_zoned_datetime(zone.clone()).datetime();
        (shown.date(), Some(shown.time()))
    }

    fn timestamp(&self, _: &TimeZone) -> Option<Timestamp> {
        Some(*self)
    }
}

impl private::Sealed for ZonedDateTime {
    fn civil(&self, zone: &TimeZone) -> (civil::Date, Option<civil::Time>) {
        if self.time_zone().iana_name() == Some("UTC") {
            return self.timestamp().civil(zone);
        }
        (self.date(), Some(self.time()))
    }

    fn timestamp(&self, _: &TimeZone) -> Option<Timestamp> {
        Some(self.timestamp())
    }
}

impl private::Sealed for civil::DateTime {
    fn civil(&self, _: &TimeZone) -> (civil::Date, Option<civil::Time>) {
        (self.date(), Some(self.time()))
    }

    fn timestamp(&self, zone: &TimeZone) -> Option<Timestamp> {
        zone.to_ambiguous_timestamp(*self).compatible().ok()
    }
}

impl private::Sealed for civil::Date {
    fn civil(&self, _: &TimeZone) -> (civil::Date, Option<civil::Time>) {
        (*self, None)
    }

    fn timestamp(&self, zone: &TimeZone) -> Option<Timestamp> {
        self.to_datetime(civil::Time::midnight()).timestamp(zone)
    }
}

impl<I: Instant + ?Sized> private::Sealed for &I {
    fn civil(&self, zone: &TimeZone) -> (civil::Date, Option<civil::Time>) {
        (**self).civil(zone)
    }

    fn timestamp(&self, zone: &TimeZone) -> Option<Timestamp> {
        (**self).timestamp(zone)
    }
}

impl Instant for Timestamp {}
impl Instant for ZonedDateTime {}
impl Instant for civil::DateTime {}
impl Instant for civil::Date {}
impl<I: Instant + ?Sized> Instant for &I {}

/// The date of `value` in the current locale.
#[must_use]
pub fn date(value: impl Instant, style: Style) -> String {
    date_in(&crate::locale(), value, style)
}

/// [`date`] in `locale`.
#[must_use]
pub fn date_in(locale: &str, value: impl Instant, style: Style) -> String {
    let (day, _) = value.civil(&super::time_zone());
    format(locale, Kind::Date, style, day, None)
}

/// The time of day of `value` in the current locale; empty for a [`civil::Date`].
#[must_use]
pub fn time(value: impl Instant, style: Style) -> String {
    time_in(&crate::locale(), value, style)
}

/// [`time`] in `locale`.
#[must_use]
pub fn time_in(locale: &str, value: impl Instant, style: Style) -> String {
    match value.civil(&super::time_zone()) {
        (day, Some(clock)) => format(locale, Kind::Time, style, day, Some(clock)),
        (_, None) => String::new(),
    }
}

/// The date and time of `value` in the current locale, both in `style`; the date alone for a
/// [`civil::Date`].
#[must_use]
pub fn datetime(value: impl Instant, style: Style) -> String {
    datetime_in(&crate::locale(), value, style)
}

/// [`datetime`] in `locale`.
#[must_use]
pub fn datetime_in(locale: &str, value: impl Instant, style: Style) -> String {
    match value.civil(&super::time_zone()) {
        (day, Some(clock)) => format(locale, Kind::DateTime, style, day, Some(clock)),
        (day, None) => format(locale, Kind::Date, style, day, None),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Kind {
    Date,
    Time,
    DateTime,
}

/// One formatter per kind and style. Static field sets keep the binary to the patterns used;
/// the Gregorian calendar keeps it to one calendar's data.
enum Formatter {
    Date(FixedCalendarDateTimeFormatter<Gregorian, YMD>),
    WeekdayDate(FixedCalendarDateTimeFormatter<Gregorian, YMDE>),
    Time(NoCalendarFormatter<T>),
    DateTime(FixedCalendarDateTimeFormatter<Gregorian, YMDT>),
    WeekdayDateTime(FixedCalendarDateTimeFormatter<Gregorian, YMDET>),
}

thread_local! {
    static FORMATTERS: super::Formatters<(LanguageIdentifier, Kind, Style), Option<Formatter>> =
        Default::default();
}

impl Formatter {
    /// Construction only fails without data, which compiled data always has.
    fn new(language: &LanguageIdentifier, kind: Kind, style: Style) -> Option<Self> {
        let prefs = (&Locale::from(language.clone())).into();
        let length = match style {
            Style::Short => Length::Short,
            Style::Medium => Length::Medium,
            Style::Long | Style::Full => Length::Long,
        };
        let date = YMD::for_length(length);
        let weekday_date = YMDE::for_length(length);
        let with_seconds = style != Style::Short;
        let formatter = match (kind, style) {
            (Kind::Date, Style::Full) => {
                Self::WeekdayDate(FixedCalendarDateTimeFormatter::try_new(prefs, weekday_date).ok()?)
            }
            (Kind::Date, _) => Self::Date(FixedCalendarDateTimeFormatter::try_new(prefs, date).ok()?),
            (Kind::Time, _) => {
                let time = if with_seconds { T::hms() } else { T::hm() };
                Self::Time(NoCalendarFormatter::try_new(prefs, time).ok()?)
            }
            (Kind::DateTime, Style::Full) => Self::WeekdayDateTime(
                FixedCalendarDateTimeFormatter::try_new(prefs, weekday_date.with_time_hms()).ok()?,
            ),
            (Kind::DateTime, _) => {
                let date_time = if with_seconds {
                    date.with_time_hms()
                } else {
                    date.with_time_hm()
                };
                Self::DateTime(FixedCalendarDateTimeFormatter::try_new(prefs, date_time).ok()?)
            }
        };
        Some(formatter)
    }

    fn write(&self, day: Date<Gregorian>, clock: Time) -> String {
        let date_time = DateTime { date: day, time: clock };
        match self {
            Self::Date(formatter) => formatter.format(&date_time.date).write_to_string().into_owned(),
            Self::WeekdayDate(formatter) => formatter.format(&date_time.date).write_to_string().into_owned(),
            Self::Time(formatter) => formatter.format(&date_time.time).write_to_string().into_owned(),
            Self::DateTime(formatter) => formatter.format(&date_time).write_to_string().into_owned(),
            Self::WeekdayDateTime(formatter) => formatter.format(&date_time).write_to_string().into_owned(),
        }
    }
}

fn format(locale: &str, kind: Kind, style: Style, day: civil::Date, clock: Option<civil::Time>) -> String {
    let language = super::icu_language(locale);
    let formatter = super::cached(&FORMATTERS, (language.clone(), kind, style), || {
        Formatter::new(&language, kind, style)
    });
    let clock = clock.unwrap_or(civil::Time::midnight());
    match (formatter.as_ref(), icu_date(day), icu_time(clock)) {
        (Some(formatter), Some(day), Some(icu_clock)) => formatter.write(day, icu_clock),
        _ => plain(kind, day, clock),
    }
}

fn icu_date(day: civil::Date) -> Option<Date<Gregorian>> {
    let month = u8::try_from(day.month()).ok()?;
    let day_of_month = u8::try_from(day.day()).ok()?;
    Date::try_new_gregorian(i32::from(day.year()), month, day_of_month).ok()
}

fn icu_time(clock: civil::Time) -> Option<Time> {
    Time::try_new(
        u8::try_from(clock.hour()).ok()?,
        u8::try_from(clock.minute()).ok()?,
        u8::try_from(clock.second()).ok()?,
        u32::try_from(clock.subsec_nanosecond()).ok()?,
    )
    .ok()
}

/// ISO 8601 text, for when ICU can't format a value.
fn plain(kind: Kind, day: civil::Date, clock: civil::Time) -> String {
    let clock = format!("{:02}:{:02}:{:02}", clock.hour(), clock.minute(), clock.second());
    match kind {
        Kind::Date => day.to_string(),
        Kind::Time => clock.to_string(),
        Kind::DateTime => format!("{day} {clock}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requested_tags_do_not_grow_the_cache() {
        let day = civil::date(2026, 12, 6);
        let letters = || b'A'..=b'Z';
        for tag in letters().flat_map(|a| letters().map(move |b| format!("en-{}{}", a as char, b as char))) {
            assert!(!date_in(&tag, day, Style::Short).is_empty(), "{tag}");
            assert!(FORMATTERS.with_borrow(std::collections::HashMap::len) <= super::super::FORMATTERS_LIMIT);
        }
    }

    #[test]
    fn locales_icu_does_not_know_format_with_the_root_locale() {
        let day = civil::date(2026, 12, 6);
        for unknown in ["tlh", "not a locale!", ""] {
            assert_eq!(
                date_in(unknown, day, Style::Medium),
                date_in("und", day, Style::Medium),
                "{unknown:?}"
            );
        }
        assert_eq!(date_in("und", day, Style::Medium), "2026 M12 6");
    }
}
