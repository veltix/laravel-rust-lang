import { describe, expect, it } from 'vitest';

import fixture from '../../laravel-rust-lang-macros/tests-shared/formatting.json';
import { createTranslator, type Entry, type LangProps } from '../src/index';

function props(messages: Record<string, Entry>, locale = 'en'): LangProps {
    return { locale, fallback_locale: 'en', locales: [locale], messages, alternates: [] };
}

describe('shared formatting fixture', () => {
    for (const [i, c] of fixture.entries()) {
        it(`#${i} ${c.locale} ${JSON.stringify(c.entry)} count=${c.count}`, () => {
            const messages: Record<string, Entry> = c.entry === null ? {} : { k: c.entry as Entry };
            const lang = createTranslator(props(messages, c.locale));
            const params = c.params as Record<string, string | number>;
            const out = c.count === null ? lang.t('k', params) : lang.choice('k', c.count, params);
            expect(out).toBe(c.expected);
        });
    }
});

describe('createTranslator', () => {
    it('returns the key for a missing key', () => {
        expect(createTranslator(props({})).t('nope.key')).toBe('nope.key');
        expect(createTranslator(props({})).choice('nope.key', 2)).toBe('nope.key');
    });

    it('has() reports usable keys only', () => {
        const lang = createTranslator(
            props({ a: 'x', n: { one: 'a', other: 'b' }, broken: { one: 'a' }, toString: 'oops' }),
        );
        expect(lang.has('a')).toBe(true);
        expect(lang.has('n')).toBe(true);
        expect(lang.has('broken')).toBe(false);
        expect(lang.has('missing')).toBe(false);
        expect(lang.has('constructor')).toBe(false);
        expect(lang.t('constructor')).toBe('constructor');
    });

    it('exposes locale and alternates', () => {
        const alternates = [{ locale: 'et', name: 'Eesti', url: '/et', active: true }];
        const lang = createTranslator({ ...props({}, 'et'), alternates });
        expect(lang.locale).toBe('et');
        expect(lang.alternates).toBe(alternates);
    });

    it('choice() fills :count', () => {
        const lang = createTranslator(props({ n: { one: ':count item', other: ':count items' } }));
        expect(lang.choice('n', 3)).toBe('3 items');
    });
});
