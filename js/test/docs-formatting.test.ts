import { describe, expect, it, vi } from 'vitest';

import type { LangProps } from '../src/index';
import { fixture, referenceBlocks } from './fixtures/docs/lang';

const lang: LangProps = {
    locale: 'et',
    fallback_locale: 'en',
    locales: ['et', 'en'],
    messages: {},
    alternates: [],
    timezone: 'Europe/Tallinn',
};

describe('formatting reference sample', () => {
    it('is copied verbatim from references/formatting.md and the README', async () => {
        const sample = await fixture('formatting.ts');
        expect(await referenceBlocks('formatting.md', 'ts')).toContain(sample);
        expect(await readme()).toContain('```ts\n' + sample + '```');
    });

    it('shows what its comments say', async () => {
        vi.stubGlobal('lang', lang);
        const { shown, fromSeconds } = await import('./fixtures/docs/formatting');
        const nbsp = (text: string) => text.replace(' ', ' ');
        expect(shown).toEqual([
            '7. dets 2026',
            '07.12.26, 00:30',
            '2 päeva eest',
            '1234,5',
            '1,23',
            '26%',
            nbsp('1,2 MB'),
            nbsp('1234,50 €'),
        ]);
        expect(fromSeconds).toBe('7. dets 2026');
    });
});

async function readme(): Promise<string> {
    const { readFile } = await import('node:fs/promises');
    const { resolve } = await import('node:path');
    return readFile(resolve(__dirname, '../README.md'), 'utf8');
}
