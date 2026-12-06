import {
    type DateInput,
    formatCurrency,
    formatDate,
    formatDateTime,
    formatFileSize,
    formatNumber,
    formatPercent,
    formatRelative,
    formatTime,
    type NumberInput,
    type Style,
} from './intl.js';

export * from './intl.js';

export type PluralCategory = 'zero' | 'one' | 'two' | 'few' | 'many' | 'other';
export type Entry = string | Partial<Record<PluralCategory, string>>;
export type Params = Record<string, string | number>;

export interface Alternate {
    locale: string;
    name: string;
    url: string;
    active: boolean;
}

export interface LangProps {
    locale: string;
    fallback_locale: string;
    locales: string[];
    messages: Record<string, Entry>;
    alternates: Alternate[];
    /** `LANG_TIMEZONE`, which timestamps show in; UTC when missing. */
    timezone?: string;
}

/** A translatable field: text per locale, as the Rust `Translations` serializes. */
export type Translated = Record<string, string> | string | null | undefined;

export interface Translator {
    t: (key: string, params?: Params) => string;
    choice: (key: string, count: number, params?: Params) => string;
    has: (key: string) => boolean;
    /** A `{locale: text}` value in the current locale; see {@link translated}. */
    translated: (value: Translated) => string;
    /** The date of `value`, medium unless `style` says otherwise; see {@link formatDate}. */
    formatDate: (value: DateInput, style?: Style) => string;
    /** The time of `value`, short unless `style` says otherwise. */
    formatTime: (value: DateInput, style?: Style) => string;
    /** The date and time of `value`, medium unless `style` says otherwise. */
    formatDateTime: (value: DateInput, style?: Style) => string;
    /** "3 days ago", "in 2 hours", from `now` (the clock by default). */
    formatRelative: (value: DateInput, now?: DateInput) => string;
    /** At most three fraction digits, or exactly `digits`. */
    formatNumber: (value: NumberInput, digits?: number) => string;
    formatPercent: (ratio: NumberInput) => string;
    formatFileSize: (bytes: number) => string;
    formatCurrency: (amount: NumberInput, code: string) => string;
    locale: string;
    alternates: Alternate[];
}

/** Used when the page carries no `lang` prop: every key translates to itself. */
const EMPTY: LangProps = { locale: '', fallback_locale: '', locales: [], messages: {}, alternates: [] };

/** `count` must be an integer: the Rust side takes an `i64`, so non-integers have no equivalent.
 * Mirrors `format.rs` in the laravel-rust-lang crate: keep the two in step (see formatting.json). */
export function createTranslator(lang: LangProps | null | undefined): Translator {
    lang ??= EMPTY;
    const messages = new Map(Object.entries(lang.messages));
    const rules = pluralRules(lang.locale);

    function translate(key: string, params: Params | undefined, count: number | null): string {
        const entry = messages.get(key);
        if (entry === undefined) return key;

        let text: string | undefined;
        const isPlural = typeof entry !== 'string';
        if (!isPlural) {
            text = entry;
        } else {
            const category = count === null ? 'other' : (rules?.select(Math.abs(count)) ?? 'other');
            text = entry[category as PluralCategory] ?? entry.other;
            if (text === undefined) return key;
        }
        const out = replacePlaceholders(text, candidates(params, count));
        // Like the Rust side, a plural that formats to nothing falls back to the key.
        return out === '' && isPlural ? key : out;
    }

    return {
        t: (key, params) => translate(key, params, null),
        choice: (key, count, params) => translate(key, params, count),
        has(key) {
            const entry = messages.get(key);
            return entry !== undefined && (typeof entry === 'string' || typeof entry.other === 'string');
        },
        translated: (value) => translated(value, lang),
        formatDate: (value, style) => formatDate(value, style, lang),
        formatTime: (value, style) => formatTime(value, style, lang),
        formatDateTime: (value, style) => formatDateTime(value, style, lang),
        formatRelative: (value, now) => formatRelative(value, now, lang),
        formatNumber: (value, digits) => formatNumber(value, digits, lang),
        formatPercent: (ratio) => formatPercent(ratio, lang),
        formatFileSize: (bytes) => formatFileSize(bytes, lang),
        formatCurrency: (amount, code) => formatCurrency(amount, code, lang),
        locale: lang.locale,
        alternates: lang.alternates,
    };
}

/** Text for `lang.locale`, else `fallback_locale`, else the first non-empty text in `locales`
 * order, else any non-empty text, else `""`; empty text counts as missing. A plain string is
 * returned as is. Mirrors `Translations::get_or_fallback_in` (see translated.json). */
export function translated(value: Translated, lang: LangProps | null | undefined): string {
    if (value === null || value === undefined) return '';
    if (typeof value === 'string') return value;
    const text = (locale: string): string | undefined => {
        if (!Object.hasOwn(value, locale)) return undefined;
        const found = value[locale];
        return typeof found === 'string' && found !== '' ? found : undefined;
    };
    const { locale = '', fallback_locale = '', locales = [] } = lang ?? {};
    for (const wanted of [locale, fallback_locale, ...locales]) {
        const found = text(wanted);
        if (found !== undefined) return found;
    }
    for (const other of Object.keys(value).sort()) {
        const found = text(other);
        if (found !== undefined) return found;
    }
    return '';
}

function pluralRules(locale: string): Intl.PluralRules | null {
    try {
        return new Intl.PluralRules(locale);
    } catch {
        return null;
    }
}

/** Supplied names, longest first (stable, so ties keep the caller's order). */
function candidates(params: Params | undefined, count: number | null): [string, string][] {
    const list: [string, string][] = Object.entries(params ?? {})
        .filter(([name]) => name !== '')
        .map(([name, value]) => [name, String(value)]);
    if (count !== null && !list.some(([name]) => lowerAscii(name) === 'count')) {
        list.push(['count', String(count)]);
    }
    return list.sort((a, b) => b[0].length - a[0].length);
}

const isTokenChar = (c: string) => /[A-Za-z_]/.test(c);

function lowerAscii(s: string): string {
    return s.replace(/[A-Z]/g, (c) => c.toLowerCase());
}

function replacePlaceholders(text: string, names: [string, string][]): string {
    let out = '';
    let i = 0;
    while (i < text.length) {
        const c = text[i];
        if (c !== ':') {
            out += c;
            i += 1;
            continue;
        }
        let end = i + 1;
        while (end < text.length && isTokenChar(text[end])) end += 1;
        const token = text.slice(i + 1, end);
        const hit = names.find(
            ([name]) => token.length >= name.length && lowerAscii(token.slice(0, name.length)) === lowerAscii(name),
        );
        if (hit) {
            out += applyCasing(token.slice(0, hit[0].length), hit[1]);
            i += 1 + hit[0].length;
        } else {
            out += ':';
            i += 1;
        }
    }
    return out;
}

function applyCasing(written: string, value: string): string {
    const hasLower = /[a-z]/.test(written);
    const hasUpper = /[A-Z]/.test(written);
    if (hasUpper && !hasLower) return value.toUpperCase();
    if (/[A-Z]/.test(written[0])) {
        const [first = '', ...rest] = value;
        return first.toUpperCase() + rest.join('');
    }
    return value;
}
