import { describe, expect, it } from 'vitest';

import fixture from './fixtures/translated.json';
import { createTranslator, translated, type LangProps } from '../src/index';

describe('shared translated fixture', () => {
    for (const [i, c] of fixture.cases.entries()) {
        it(`#${i} ${c.name}`, () => {
            const lang: LangProps = {
                locale: c.locale,
                fallback_locale: fixture.config.fallback_locale,
                locales: fixture.config.locales,
                messages: {},
                alternates: [],
            };
            const value = c.value as Record<string, string> | string | null;
            expect(translated(value, lang)).toBe(c.expected);
            expect(createTranslator(lang).translated(value)).toBe(c.expected);
        });
    }
});

describe('translated', () => {
    it('treats undefined as empty and ignores non-string texts', () => {
        const lang = createTranslator(null);
        expect(lang.translated(undefined)).toBe('');
        expect(lang.translated({ en: 5 as unknown as string, et: 'Tere' })).toBe('Tere');
    });
});
