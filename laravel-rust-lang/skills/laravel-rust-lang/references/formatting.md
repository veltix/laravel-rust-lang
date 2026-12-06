# Formatting dates and numbers

The crate's `fmt` feature (default) formats dates, times, relative times, numbers, percentages, file sizes and money in the current locale from CLDR data (ICU4X). The README's "Dates and numbers" section has the full rules.

```dotenv
LANG_TIMEZONE=Europe/Tallinn   # IANA name, default UTC; an unknown name stops boot
```

## Rust

`laravel_rust_lang::fmt` has `date`, `time`, `datetime` (with `Style::{Short, Medium, Long, Full}`), `for_humans`, `number`, `number_with`, `percent`, `file_size` and `currency`. Each has an `_in(locale, ..)` variant. Dates take a `Timestamp`, `ZonedDateTime`, `civil::DateTime` or `civil::Date`.

- A `Timestamp`, and a `ZonedDateTime` in UTC (what `laravel::now()` returns), show in `LANG_TIMEZONE`; other zoned values keep their zone; civil values show as written.
- `for_humans` is always numeric ("1 day ago"), floors to whole units (seconds, minutes, hours, days under 30, 30-day months under 12, then 365-day years) and measures from `laravel::now()`, so tests can move the clock.
- `currency(1234.5, "EUR")` is `€1,234.50` in `en` and `1234,50 €` in `et`; the code is ISO 4217 in either case, with the currency's own fraction digits (`JPY` none). Estonian groups only from five digits (`1234,5`, `12 345,5`).
- Nothing panics: `NaN`, infinities, negative zero and unknown locales (fallback locale, else ICU root) all format.

## MiniJinja

`date_local(style)`, `time_local(style)`, `datetime_local(style)` (`"short"`, `"medium"`, `"long"`, `"full"`), `for_humans_local`, `number(digits)`, `percent`, `file_size` and `currency(code)`. They take Jiff's serialized dates (ISO 8601 text) or Unix seconds, and numbers or numeric text; a missing value shows nothing and any other value shows as itself.

```html
{{ post.created_at|date_local("long") }} · {{ post.created_at|for_humans_local }}
{{ order.total|currency("EUR") }} · {{ upload.size|file_size }} · {{ share|percent }}
```

## React, Vue, Svelte

The translator from `useLang()` (or `createTranslator(lang)`) has `formatDate`, `formatTime`, `formatDateTime`, `formatRelative(value, now?)`, `formatNumber`, `formatPercent`, `formatFileSize` and `formatCurrency`; standalone versions take `lang` last. They use `lang.locale` and the `lang.timezone` the Inertia prop carries.

```ts
import { createTranslator, formatCurrency, type LangProps } from 'laravel-rust-lang';

declare const lang: LangProps; // page.props.lang: locale 'et', timezone 'Europe/Tallinn'

const { formatDate, formatDateTime, formatRelative, formatNumber, formatPercent, formatFileSize } = createTranslator(lang);

export const shown = [
    formatDate('2026-12-06T22:30:00Z'), // '7. dets 2026'  (a timestamp shows in lang.timezone)
    formatDateTime('2026-12-06T22:30:00Z', 'short'), // '07.12.26, 00:30'
    formatRelative('2026-12-04T12:00:00Z', new Date('2026-12-06T12:00:00Z')), // '2 päeva eest'
    formatNumber(1234.5), // '1234,5'
    formatNumber(1.23456, 2), // '1,23'
    formatPercent(0.256), // '26%'
    formatFileSize(1_258_291), // '1,2 MB'
    formatCurrency(1234.5, 'EUR', lang), // '1234,50 €'
];

// Numbers are Unix seconds, not milliseconds: `Date.now() / 1000`, or pass a `Date`.
export const fromSeconds = formatDate(1_796_596_200); // '7. dets 2026'
```

## Pitfalls

- A number passed as a date is Unix **seconds**. `formatDate(Date.now())` is the year 58000; pass a `Date` or `Date.now() / 1000`.
- Browsers and ICU4X differ in two places: `en` AM/PM uses U+202F in Rust (current Chrome and Node a plain U+0020 space), and the `et` long date is `6 detsember 2026` in Rust but `6. detsember 2026` in browsers. Render the string on the server and send it when it must match exactly (this also avoids hydration mismatches, notably for relative times).
- The JS formatters need `Intl.NumberFormat` v3: Chrome 106+, Safari 15.4+, Firefox 116+, Node 20+. Fraction digits are capped at 100, zoned strings without an offset are not formatted (returned as is), and extended years are unsupported. A value they can't read comes back as written, never as an error.
- Numbering systems (`-u-nu-`) aren't supported in Rust; `fmt` uses `icu_experimental =0.7.0`, which may conflict with an application that depends on another version. `default-features = false` drops `fmt` (about 0.94 MiB of binary).
