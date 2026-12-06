import type { LangProps } from './index.js';

/** How much detail a date or time shows, as CLDR's lengths. */
export type Style = 'short' | 'medium' | 'long' | 'full';

/** A `Date`, Unix seconds, or text as the Rust side serializes Jiff values: a timestamp
 * (`2026-12-06T22:30:00Z`), a zoned value (`2026-12-06T14:05:09+02:00[Europe/Tallinn]`), a
 * civil date and time (`2026-12-06T09:30:00`) or a civil date (`2026-12-06`). */
export type DateInput = Date | number | string | null | undefined;

/** A number, a bigint, or numeric text (`"1234.5"`). */
export type NumberInput = number | bigint | string;

type Lang = Pick<LangProps, 'locale' | 'fallback_locale' | 'timezone'> | null | undefined;

// These mirror `laravel_rust_lang::fmt` and are checked against it by formatting-intl.json.

/** The date of `value`; timestamps and UTC zoned values show in `lang.timezone`, other zoned values in their own zone. */
export function formatDate(value: DateInput, style: Style | undefined, lang: Lang): string {
    const moment = momentOf(value, timeZone(lang));
    if (!moment) return asIs(value);
    return dateTimeFormat(locale(lang), moment.zone, DATE[style ?? 'medium']).format(moment.date);
}

/** The time of day of `value`; empty for a civil date. */
export function formatTime(value: DateInput, style: Style | undefined, lang: Lang): string {
    const moment = momentOf(value, timeZone(lang));
    if (!moment) return asIs(value);
    if (moment.dateOnly) return '';
    return dateTimeFormat(locale(lang), moment.zone, TIME[style ?? 'short']).format(moment.date);
}

/** The date and time of `value`, both in `style`; the date alone for a civil date. */
export function formatDateTime(value: DateInput, style: Style | undefined, lang: Lang): string {
    const moment = momentOf(value, timeZone(lang));
    if (!moment) return asIs(value);
    const options = (moment.dateOnly ? DATE : DATE_TIME)[style ?? 'medium'];
    return dateTimeFormat(locale(lang), moment.zone, options).format(moment.date);
}

const MINUTE = 60;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;
const MONTH = 30 * DAY;
const YEAR = 365 * DAY;

/** How long ago `value` was, or how long until it comes, from `now` (the clock by default):
 * whole counts, always numeric, in the largest unit that fits, as `for_humans` picks it. The
 * present counts as past ("0 seconds ago"). Civil values are read in `lang.timezone`. */
export function formatRelative(value: DateInput, now: DateInput, lang: Lang): string {
    const zone = timeZone(lang);
    const then = instantOf(value, zone);
    const from = now === undefined || now === null ? Date.now() : instantOf(now, zone);
    if (then === null || from === null) return asIs(value);
    const seconds = Math.trunc((then - from) / 1000);
    const elapsed = Math.abs(seconds);
    const [unit, count]: [Intl.RelativeTimeFormatUnit, number] =
        elapsed < MINUTE
            ? ['second', elapsed]
            : elapsed < HOUR
              ? ['minute', Math.floor(elapsed / MINUTE)]
              : elapsed < DAY
                ? ['hour', Math.floor(elapsed / HOUR)]
                : elapsed < MONTH
                  ? ['day', Math.floor(elapsed / DAY)]
                  : elapsed < 12 * MONTH
                    ? ['month', Math.floor(elapsed / MONTH)]
                    : ['year', Math.max(1, Math.floor(elapsed / YEAR))];
    // -0 makes "now" past: "0 seconds ago".
    const amount = seconds <= 0 ? -count : count;
    const tag = locale(lang);
    const formatter = cached(`relative|${tag}`, () => new Intl.RelativeTimeFormat(tag, { numeric: 'always' }));
    return formatter.format(amount, unit);
}

/** A number with at most three fraction digits, or exactly `digits` (up to 100, Intl's limit),
 * rounding halves away from zero. Negative zero shows as `0`. */
export function formatNumber(value: NumberInput, digits: number | undefined, lang: Lang): string {
    const exact = decimal(value);
    if (exact === null) return String(value);
    const options: Intl.NumberFormatOptions =
        digits === undefined
            ? { maximumFractionDigits: 3 }
            : { minimumFractionDigits: fractionDigits(digits), maximumFractionDigits: fractionDigits(digits) };
    return numberFormat(locale(lang), options).format(exact);
}

/** A ratio as a whole percentage: 0.256 is "26%". */
export function formatPercent(ratio: NumberInput, lang: Lang): string {
    const exact = decimal(ratio);
    if (exact === null) return String(ratio);
    return numberFormat(locale(lang), { style: 'percent', maximumFractionDigits: 0 }).format(exact);
}

const UNITS = ['B', 'KB', 'MB', 'GB', 'TB'];

/** Whole bytes in 1024-based units, with one fraction digit below 10 and a no-break space
 * before the unit: "1.2 MB". */
export function formatFileSize(bytes: number, lang: Lang): string {
    if (!Number.isFinite(bytes) || bytes < 0) return String(bytes);
    const whole = Math.floor(bytes);
    if (whole < 1024) return `${formatNumber(whole, undefined, lang)} B`;
    let size = whole;
    let unit = 0;
    while (size >= 1024 && unit < UNITS.length - 1) {
        size /= 1024;
        unit += 1;
    }
    // Rounding can reach the next unit: 1023.99 KB shows as 1.0 MB, not 1024 KB.
    if (Math.round(size) >= 1024 && unit < UNITS.length - 1) {
        size /= 1024;
        unit += 1;
    }
    const digits = Math.round(size * 10) < 100 ? 1 : 0;
    return `${formatNumber(size, digits, lang)} ${UNITS[unit]}`;
}

/** An amount of money with the currency's symbol and fraction digits; `code` is an ISO 4217
 * code in either case. Any other code follows the number, with two fraction digits, after a
 * no-break space. An amount that rounds to zero shows without a sign. */
export function formatCurrency(amount: NumberInput, code: string, lang: Lang): string {
    const exact = decimal(amount);
    if (exact === null) return String(amount);
    if (/^[A-Za-z]{3}$/.test(code)) {
        const currency = code.toUpperCase();
        return numberFormat(locale(lang), { style: 'currency', currency }).format(exact);
    }
    const number = formatNumber(amount, 2, lang);
    return code === '' ? number : `${number} ${code}`;
}

// Short dates and times use CLDR's styles; the others name the fields, as ICU4X's field sets do,
// so et's times read "0:30:00" on both sides.
const HMS: Intl.DateTimeFormatOptions = { hour: 'numeric', minute: '2-digit', second: '2-digit' };

const DATE: Record<Style, Intl.DateTimeFormatOptions> = {
    short: { dateStyle: 'short' },
    medium: { dateStyle: 'medium' },
    long: { dateStyle: 'long' },
    full: { dateStyle: 'full' },
};

const TIME: Record<Style, Intl.DateTimeFormatOptions> = {
    short: { timeStyle: 'short' },
    medium: HMS,
    long: HMS,
    full: HMS,
};

const DATE_TIME: Record<Style, Intl.DateTimeFormatOptions> = {
    short: { dateStyle: 'short', timeStyle: 'short' },
    medium: { year: 'numeric', month: 'short', day: 'numeric', ...HMS },
    long: { year: 'numeric', month: 'long', day: 'numeric', ...HMS },
    full: { weekday: 'long', year: 'numeric', month: 'long', day: 'numeric', ...HMS },
};

interface Moment {
    date: Date;
    /** The zone it shows in; civil values show as written, in UTC. */
    zone: string;
    /** Civil, read in the configured zone for relative times. */
    civil: boolean;
    dateOnly: boolean;
}

const CIVIL = /^(-?\d{4,6})-(\d\d)-(\d\d)(?:T(\d\d):(\d\d)(?::(\d\d)(\.\d+)?)?)?$/;
const ZONED = /^(.+)\[([^\]]+)\]$/;
const OFFSET = /T.*(?:Z|[+-]\d\d(?::?\d\d)?)$/i;

function momentOf(value: DateInput, zone: string): Moment | null {
    if (value instanceof Date) return valid(value) ? { date: value, zone, civil: false, dateOnly: false } : null;
    if (typeof value === 'number') return momentOf(new Date(value * 1000), zone);
    if (typeof value !== 'string') return null;
    const zoned = ZONED.exec(value);
    if (zoned) {
        // Without an offset `new Date()` would read the time in the host's zone.
        if (!OFFSET.test(zoned[1])) return null;
        const date = new Date(zoned[1]);
        if (!valid(date) || !knownZone(zoned[2])) return null;
        // As in Rust, a value in UTC (what `now()` returns) is an instant: shown in the configured zone.
        return { date, zone: zoned[2] === 'UTC' ? zone : zoned[2], civil: false, dateOnly: false };
    }
    if (OFFSET.test(value)) return momentOf(new Date(value), zone);
    const civil = CIVIL.exec(value);
    if (!civil) return null;
    const [, year, month, day, hour = '0', minute = '0', second = '0'] = civil;
    const date = new Date(Date.UTC(2000, Number(month) - 1, Number(day), Number(hour), Number(minute), Number(second)));
    date.setUTCFullYear(Number(year));
    if (!valid(date) || date.getUTCDate() !== Number(day)) return null;
    return { date, zone: 'UTC', civil: true, dateOnly: civil[4] === undefined };
}

/** The exact moment in milliseconds, reading civil values in `zone`. */
function instantOf(value: DateInput, zone: string): number | null {
    const moment = momentOf(value, zone);
    if (!moment) return null;
    if (!moment.civil) return moment.date.getTime();
    const wall = moment.date.getTime();
    const guess = wall - zoneOffset(wall, zone);
    return wall - zoneOffset(guess, zone);
}

/** How far ahead of UTC `zone`'s clocks are at `ms`. */
function zoneOffset(ms: number, zone: string): number {
    const parts = dateTimeFormat('en-US', zone, {
        year: 'numeric',
        month: 'numeric',
        day: 'numeric',
        hour: 'numeric',
        minute: 'numeric',
        second: 'numeric',
        hourCycle: 'h23',
        era: 'short',
    }).formatToParts(new Date(ms));
    const part = (type: Intl.DateTimeFormatPartTypes) => Number(parts.find((p) => p.type === type)?.value ?? 0);
    const era = parts.find((p) => p.type === 'era')?.value;
    const year = era === 'BC' ? 1 - part('year') : part('year');
    const wall = new Date(Date.UTC(2000, part('month') - 1, part('day'), part('hour'), part('minute'), part('second')));
    wall.setUTCFullYear(year);
    return wall.getTime() - (ms - (((ms % 1000) + 1000) % 1000));
}

function valid(date: Date): boolean {
    return !Number.isNaN(date.getTime());
}

function asIs(value: DateInput): string {
    if (value === null || value === undefined || value instanceof Date) return '';
    return String(value);
}

type Exact = bigint | Intl.StringNumericLiteral;

/** The value as Intl takes it exactly: shortest round-trip text for numbers, as Rust prints them. */
function decimal(value: NumberInput): Exact | null {
    if (typeof value === 'bigint') return value;
    if (typeof value === 'number') return String(value) as Intl.StringNumericLiteral;
    const text = value.trim();
    return /^[+-]?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?$/i.test(text) ? (text as Intl.StringNumericLiteral) : null;
}

function fractionDigits(digits: number): number {
    return Math.min(100, Math.max(0, Math.trunc(digits) || 0));
}

function timeZone(lang: Lang): string {
    const zone = lang?.timezone;
    return zone && knownZone(zone) ? zone : 'UTC';
}

function knownZone(zone: string): boolean {
    return remembered(`zone|${zone}`, () => {
        try {
            dateTimeFormat('en-US', zone, {});
            return true;
        } catch {
            return false;
        }
    });
}

/** `lang.locale` when Intl knows it, else `fallback_locale`, else Intl's default. */
function locale(lang: Lang): string | undefined {
    return [lang?.locale, lang?.fallback_locale].find((tag) => tag && supported(tag)) ?? undefined;
}

function supported(tag: string): boolean {
    return remembered(`locale|${tag}`, () => {
        try {
            return Intl.NumberFormat.supportedLocalesOf(tag).length > 0;
        } catch {
            return false;
        }
    });
}

function numberFormat(tag: string | undefined, options: Intl.NumberFormatOptions): Intl.NumberFormat {
    return cached(`number|${tag}|${JSON.stringify(options)}`, () =>
        new Intl.NumberFormat(tag, { signDisplay: 'negative', ...options }),
    );
}

function dateTimeFormat(tag: string | undefined, zone: string, options: Intl.DateTimeFormatOptions): Intl.DateTimeFormat {
    return cached(`date|${tag}|${zone}|${JSON.stringify(options)}`, () =>
        new Intl.DateTimeFormat(tag, { ...options, timeZone: zone }),
    );
}

const FORMATTERS_LIMIT = 256;
const formatters = new Map<string, unknown>();

/** Intl formatters are slow to make; keep a bounded set. */
function cached<T>(key: string, make: () => T): T {
    if (formatters.has(key)) return formatters.get(key) as T;
    const made = make();
    if (formatters.size >= FORMATTERS_LIMIT) formatters.clear();
    formatters.set(key, made);
    return made;
}

const answers = new Map<string, boolean>();

/** Whether Intl knows a tag or zone, which requests can make up: kept, bounded, so failures
 * aren't retried on every call. */
function remembered(key: string, check: () => boolean): boolean {
    const known = answers.get(key);
    if (known !== undefined) return known;
    const answer = check();
    if (answers.size >= FORMATTERS_LIMIT) answers.clear();
    answers.set(key, answer);
    return answer;
}
