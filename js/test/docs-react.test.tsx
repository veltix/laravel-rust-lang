import { readFile } from 'node:fs/promises';
import { resolve } from 'node:path';

import { render } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import type { LangProps } from '../src/index';
import Greeting from './fixtures/docs/Greeting';
import { docsLang, fixture, expectSwitcher, referenceBlocks, singleLanguage } from './fixtures/docs/lang';
import LanguageMenu from './fixtures/docs/LanguageMenu';
import LanguageSwitcher from './fixtures/docs/LanguageSwitcher';
import PostTitle from './fixtures/docs/PostTitle';

let lang: LangProps;
vi.mock('@inertiajs/react', () => ({ usePage: () => ({ props: { lang } }) }));

describe('react reference samples', () => {
    it('are copied verbatim from references/react.md', async () => {
        const blocks = await referenceBlocks('react.md', 'tsx');
        for (const file of ['LanguageSwitcher.tsx', 'LanguageMenu.tsx', 'Greeting.tsx']) {
            expect(blocks).toContain(await fixture(file));
        }
    });

    it.each([
        ['inline links', LanguageSwitcher],
        ['dropdown', LanguageMenu],
    ])('%s render every language', (_, Switcher) => {
        lang = docsLang;
        const { container } = render(<Switcher />);
        expectSwitcher(container);
    });

    it('dropdown summarizes the current language', () => {
        lang = docsLang;
        const { container } = render(<LanguageMenu />);
        expect(container.querySelector('summary')?.innerHTML).toBe('<span lang="et">Eesti</span>');
    });

    it.each([LanguageSwitcher, LanguageMenu])('renders nothing for one language', (Switcher) => {
        lang = singleLanguage;
        const { container } = render(<Switcher />);
        expect(container.innerHTML).toBe('');
    });

    it('translates in components', () => {
        lang = docsLang;
        const { container } = render(<Greeting name="Mari" count={3} />);
        expect(container.textContent).toBe('Tere, Mari! 3 õuna');
    });
});

describe('translated sample', () => {
    it('is copied verbatim from the reference and js README, and renders the current language', async () => {
        const source = await fixture('PostTitle.tsx');
        expect(await referenceBlocks('translatable-fields.md', 'tsx')).toContain(source);
        const readme = await readFile(resolve(__dirname, '../README.md'), 'utf8');
        expect(readme).toContain('```tsx\n' + source + '```');
        lang = docsLang;
        const { container } = render(<PostTitle post={{ title: { en: 'Hello', et: 'Tere' } }} />);
        expect(container.textContent).toBe('Tere');
    });
});
