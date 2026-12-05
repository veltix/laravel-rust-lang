//! Runtime translation lookup. Missing keys return the key itself.

use crate::catalog::resolve;
use crate::format::{Entry, format};
pub use crate::locale::{locale, set_locale, with_locale};

/// Translates `key` in the current locale, falling back to the fallback locale.
#[must_use]
pub fn get(key: &str, params: &[(&str, String)]) -> String {
    translate(key, params, None)
}

/// Like [`get`], choosing the plural form for `count` (also available as `:count`).
#[must_use]
pub fn choice(key: &str, count: i64, params: &[(&str, String)]) -> String {
    translate(key, params, Some(count))
}

/// Whether `key` exists in the current locale, ignoring the fallback locale.
#[must_use]
pub fn has(key: &str) -> bool {
    let current = locale();
    resolve(key, &current).is_some_and(|(entry, from)| from == current && usable(entry))
}

#[doc(hidden)]
#[must_use]
pub fn __translate(key: &'static str, params: &[(&'static str, String)], count: Option<i64>) -> String {
    translate(key, params, count)
}

fn translate(key: &str, params: &[(&str, String)], count: Option<i64>) -> String {
    let current = locale();
    let Some((entry, _)) = resolve(key, &current) else {
        return key.to_owned();
    };
    let text = format(entry, &current, params, count);
    if text.is_empty() && matches!(entry, Entry::Plural(_)) {
        return key.to_owned();
    }
    text
}

/// A plural without an `other` form can leave a count with no text.
fn usable(entry: &Entry) -> bool {
    match entry {
        Entry::Text(_) => true,
        Entry::Plural(forms) => forms.contains_key("other"),
    }
}

/// Integer types `t!` accepts for `count`, saturating into `i64`.
#[doc(hidden)]
pub trait Count {
    fn into_count(self) -> i64;
}

macro_rules! count_lossless {
    ($($ty:ty),*) => {$(
        impl Count for $ty {
            fn into_count(self) -> i64 {
                i64::from(self)
            }
        }
    )*};
}

macro_rules! count_saturating {
    ($($ty:ty),*) => {$(
        impl Count for $ty {
            #[allow(unused_comparisons)]
            fn into_count(self) -> i64 {
                i64::try_from(self).unwrap_or(if self < 0 { i64::MIN } else { i64::MAX })
            }
        }
    )*};
}

count_lossless!(i8, i16, i32, i64, u8, u16, u32);
count_saturating!(isize, usize, u64, i128, u128);

impl<T: Count + Copy> Count for &T {
    fn into_count(self) -> i64 {
        (*self).into_count()
    }
}

#[doc(hidden)]
pub fn __count(count: impl Count) -> i64 {
    count.into_count()
}
