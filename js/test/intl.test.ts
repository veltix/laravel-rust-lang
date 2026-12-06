import { afterEach, describe, expect, it, vi } from 'vitest';

import fixture from './fixtures/formatting-intl.json';
import {
    createTranslator,
    formatCurrency,
    formatDate,
    formatDateTime,
    formatFileSize,
    formatNumber,
    formatPercent,
    formatRelative,
    formatTime,
    type LangProps,
    type Style,
    type Translator,
} from '../src/index';

function props(locale: string, timezone = fixture.timezone): LangProps {
    return { locale, fallback_locale: 'en', locales: ['et', 'en'], messages: {}, alternates: [], timezone };
}

function number(value: unknown): number {
    if (value === 'NaN') return NaN;
    if (value === 'Infinity') return Infinity;
    if (value === '-Infinity') return -Infinity;
    return value as number;
}

function run(lang: Translator, fn: string, args: unknown[]): string {
    switch (fn) {
        case 'number':
            return lang.formatNumber(number(args[0]), args[1] as number | undefined);
        case 'percent':
            return lang.formatPercent(number(args[0]));
        case 'file_size':
            return lang.formatFileSize(args[0] as number);
        case 'currency':
            return lang.formatCurrency(number(args[0]), args[1] as string);
        case 'date':
            return lang.formatDate(args[0] as string, args[1] as Style);
        case 'time':
            return lang.formatTime(args[0] as string, args[1] as Style);
        case 'datetime':
            return lang.formatDateTime(args[0] as string, args[1] as Style);
        case 'relative':
            return lang.formatRelative(args[0] as string, fixture.now);
        default:
            throw new Error(`unknown function ${fn}`);
    }
}

/** The documented differences between V8 and ICU4X, in dates and times only: V8 puts a space
 * where CLDR has U+202F (before AM/PM), and writes et's long date with a dot after the day. */
function normalize(fn: string, locale: string, style: unknown, text: string): string {
    if (!['date', 'time', 'datetime'].includes(fn)) return text;
    const spaced = text.replaceAll('\u202f', ' ');
    return locale === 'et' && style === 'long' ? spaced.replace(/^(\d+)\. /, '$1 ') : spaced;
}

describe('shared intl fixture', () => {
    for (const [i, c] of fixture.cases.entries()) {
        for (const locale of ['et', 'en'] as const) {
            it(`#${i} ${locale} ${c.fn}(${JSON.stringify(c.args)})`, () => {
                const out = run(createTranslator(props(locale)), c.fn, c.args);
                const expected = c.expected[locale];
                expect(normalize(c.fn, locale, c.args[1], out)).toBe(normalize(c.fn, locale, c.args[1], expected));
            });
        }
    }

    it('normalizes exactly the documented differences', () => {
        const changed = (locale: 'et' | 'en') =>
            fixture.cases
                .map((c, i) => [i, c] as const)
                .filter(([, c]) => normalize(c.fn, locale, c.args[1], c.expected[locale]) !== c.expected[locale])
                .map(([i]) => i);
        const withNarrowSpace = fixture.cases
            .map((c, i) => [i, c] as const)
            .filter(([, c]) => c.expected.en.includes('\u202f'))
            .map(([i]) => i);
        // The fixture holds ICU4X's text, so only U+202F is left to normalize in it.
        expect(changed('en')).toEqual(withNarrowSpace);
        expect(changed('et')).toEqual([]);
        expect(withNarrowSpace.length).toBeGreaterThan(0);
        expect(withNarrowSpace.every((i) => ['time', 'datetime'].includes(fixture.cases[i].fn))).toBe(true);
    });

    it('normalizes V8 text to ICU4X text for dates and times alone', () => {
        expect(normalize('date', 'et', 'long', '7. detsember 2026')).toBe('7 detsember 2026');
        expect(normalize('datetime', 'et', 'long', '7. detsember 2026, kell 0:30:00')).toBe('7 detsember 2026, kell 0:30:00');
        expect(normalize('date', 'et', 'medium', '7. dets 2026')).toBe('7. dets 2026');
        expect(normalize('time', 'en', 'short', '12:30\u202fAM')).toBe('12:30 AM');
        expect(normalize('number', 'en', undefined, '1\u202f000')).toBe('1\u202f000');
    });
});

describe('standalone formatters', () => {
    const et = props('et');

    it('take the lang prop last', () => {
        expect(formatNumber(12345.5, undefined, et)).toBe('12 345,5');
        expect(formatNumber(2.5, 2, et)).toBe('2,50');
        expect(formatPercent(0.256, et)).toBe('26%');
        expect(formatFileSize(1258291, et)).toBe('1,2 MB');
        expect(formatCurrency(1234.5, 'EUR', et)).toBe('1234,50 €');
        expect(formatDate('2026-12-06T22:30:00Z', 'medium', et)).toBe('7. dets 2026');
        expect(formatTime('2026-12-06T22:30:00Z', undefined, et)).toBe('00:30');
        expect(formatDateTime('2026-12-06T22:30:00Z', undefined, et)).toBe('7. dets 2026, 0:30:00');
        expect(formatRelative('2026-12-06T11:00:00Z', '2026-12-06T12:00:00Z', et)).toBe('1 tunni eest');
    });

    it('default the styles as the template filters do', () => {
        const lang = createTranslator(et);
        expect(lang.formatDate('2026-12-06T22:30:00Z')).toBe('7. dets 2026');
        expect(lang.formatTime('2026-12-06T22:30:00Z')).toBe('00:30');
        expect(lang.formatDateTime('2026-12-06T22:30:00Z')).toBe('7. dets 2026, 0:30:00');
    });
});

describe('date inputs', () => {
    const en = createTranslator(props('en', 'Europe/Tallinn'));

    it('accepts Date objects and Unix seconds', () => {
        expect(en.formatDate(new Date('2026-12-06T22:30:00Z'))).toBe('Dec 7, 2026');
        expect(en.formatDate(1796596200)).toBe('Dec 7, 2026');
    });

    it('shows nothing for null and unparseable text as itself', () => {
        expect(en.formatDate(null)).toBe('');
        expect(en.formatDate(undefined)).toBe('');
        expect(en.formatDate('not a date')).toBe('not a date');
        expect(en.formatRelative('not a date')).toBe('not a date');
        expect(en.formatDate(new Date(NaN))).toBe('');
    });

    it('shows timestamps in UTC without a timezone, or with an unknown one', () => {
        expect(createTranslator({ ...props('en'), timezone: undefined }).formatTime('2026-12-06T22:30:00Z')).toBe('10:30 PM');
        expect(createTranslator(props('en', 'Mars/Olympus')).formatDate('2026-12-06T22:30:00Z')).toBe('Dec 6, 2026');
        expect(createTranslator(null).formatNumber(1234.5)).toBe('1,234.5');
    });

    it('does not guess the zone of a zoned value without an offset', () => {
        // new Date() would read it in the host's zone; passed through instead.
        expect(en.formatDate('2026-12-06T14:05:09[Europe/Tallinn]')).toBe('2026-12-06T14:05:09[Europe/Tallinn]');
        expect(en.formatRelative('2026-12-06T14:05:09[Europe/Tallinn]', '2026-12-06T12:00:00Z')).toBe(
            '2026-12-06T14:05:09[Europe/Tallinn]',
        );
        expect(en.formatTime('2026-12-06T14:05:09+02:00[Europe/Tallinn]', 'short')).toMatch(/^2:05\sPM$/);
    });

    it('shows a UTC zoned value like a timestamp, in the configured zone', () => {
        expect(en.formatDate('2026-12-06T22:30:00+00:00[UTC]', 'long')).toBe('December 7, 2026');
    });

    it('reads civil values in the time zone for relative times', () => {
        const now = '2026-12-06T22:30:00Z';
        expect(en.formatRelative('2026-12-06', now)).toBe('1 day ago');
        expect(en.formatRelative('2026-12-08', now)).toBe('in 23 hours');
        // Summer time: midnight in Tallinn is 21:00 UTC.
        expect(en.formatRelative('2026-07-02', '2026-07-01T22:00:00Z')).toBe('1 hour ago');
    });

    afterEach(() => vi.useRealTimers());

    it('measures relative times from the clock by default', () => {
        vi.useFakeTimers();
        vi.setSystemTime(new Date('2026-12-06T12:00:00Z'));
        expect(en.formatRelative('2026-12-06T12:00:00Z')).toBe('0 seconds ago');
        expect(en.formatRelative('2026-12-09T12:00:00Z')).toBe('in 3 days');
    });
});

describe('numbers', () => {
    const en = createTranslator(props('en'));

    it('accepts bigints and numeric text', () => {
        expect(en.formatNumber(12345678901234567890n)).toBe('12,345,678,901,234,567,890');
        expect(en.formatNumber('1234.5')).toBe('1,234.5');
        expect(en.formatNumber('many')).toBe('many');
    });

    it('caps fraction digits at what Intl supports', () => {
        expect(en.formatNumber(1.5, 255)).toBe('1.5' + '0'.repeat(99));
    });

    it('shows a code it cannot use after the number', () => {
        expect(en.formatCurrency(1234.5, '')).toBe('1,234.50');
        expect(en.formatCurrency(1234.5, '€')).toBe('1,234.50 €');
    });
});

describe('caching', () => {
    afterEach(() => vi.restoreAllMocks());

    it('asks Intl once about each locale and zone, failures included', () => {
        const locales = vi.spyOn(Intl.NumberFormat, 'supportedLocalesOf');
        const lang = createTranslator({ ...props('xx-cache-probe', 'Mars/Cache-Probe'), fallback_locale: 'en-cache-probe' });
        for (let i = 0; i < 3; i++) {
            lang.formatDate('2026-12-06T22:30:00Z');
            lang.formatDate('2026-12-06T22:30:00+00:00[Mars/Cache-Probe-2]');
            lang.formatNumber(1);
        }
        const asked = locales.mock.calls.map(([tag]) => tag);
        expect(asked.filter((tag) => tag === 'xx-cache-probe')).toHaveLength(1);
        expect(asked.filter((tag) => tag === 'en-cache-probe')).toHaveLength(1);
    });

    it('does not rebuild a failing zone formatter', () => {
        const construct = vi.spyOn(Intl, 'DateTimeFormat');
        const lang = createTranslator(props('en', 'Mars/Cache-Probe-3'));
        for (let i = 0; i < 3; i++) lang.formatDate('2026-12-06T22:30:00Z');
        const failing = construct.mock.calls.filter(([, options]) => options?.timeZone === 'Mars/Cache-Probe-3');
        expect(failing).toHaveLength(1);
    });
});
