import { readFile } from 'node:fs/promises';
import { resolve } from 'node:path';

import type { LangProps } from '../../../src/index';

/** The `lang` prop the documented samples render with. */
export const docsLang: LangProps = {
    locale: 'et',
    fallback_locale: 'en',
    locales: ['et', 'en'],
    messages: {
        Language: 'Keel',
        'messages.welcome': 'Tere, :name!',
        'messages.apples': { one: ':count õun', other: ':count õuna' },
    },
    alternates: [
        { locale: 'et', name: 'Eesti', url: '/tooted/5', active: true },
        { locale: 'en', name: 'English', url: '/en/products/5', active: false },
    ],
};

export const singleLanguage: LangProps = { ...docsLang, locales: ['et'], alternates: [docsLang.alternates[0]] };

const references = resolve(__dirname, '../../../../laravel-rust-lang/skills/laravel-rust-lang/references');

/** The fenced code blocks of `language` in a reference file of the skill. */
export async function referenceBlocks(file: string, language: string): Promise<string[]> {
    const text = await readFile(resolve(references, file), 'utf8');
    return [...text.matchAll(new RegExp('```' + language + '\\n([\\s\\S]*?)```', 'g'))].map((match) => match[1]);
}

/** A documented sample copied into `test/fixtures/docs`. */
export function fixture(file: string): Promise<string> {
    return readFile(resolve(__dirname, file), 'utf8');
}

/** Checks a rendered switcher: one link per language, the current one marked. */
export function expectSwitcher(root: ParentNode): void {
    const nav = root.querySelector('nav');
    expect(nav?.getAttribute('aria-label')).toBe('Keel');
    const links = [...root.querySelectorAll('a')];
    expect(
        links.map((link) => [
            link.getAttribute('href'),
            link.getAttribute('hreflang'),
            link.getAttribute('lang'),
            link.getAttribute('aria-current'),
            link.textContent?.trim(),
        ]),
    ).toEqual([
        ['/tooted/5', 'et', 'et', 'page', 'Eesti'],
        ['/en/products/5', 'en', 'en', null, 'English'],
    ]);
}
