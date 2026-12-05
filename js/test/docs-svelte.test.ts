import { render } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';

import Greeting from './fixtures/docs/Greeting.svelte';
import { docsLang, fixture, expectSwitcher, referenceBlocks, singleLanguage } from './fixtures/docs/lang';
import LanguageMenu from './fixtures/docs/LanguageMenu.svelte';
import LanguageSwitcher from './fixtures/docs/LanguageSwitcher.svelte';
import { page } from './fixtures/inertia-page.svelte';

vi.mock('@inertiajs/svelte', async () => await import('./fixtures/inertia-page.svelte'));

describe('svelte reference samples', () => {
    it('are copied verbatim from references/svelte.md', async () => {
        const blocks = await referenceBlocks('svelte.md', 'svelte');
        for (const file of ['LanguageSwitcher.svelte', 'LanguageMenu.svelte', 'Greeting.svelte']) {
            expect(blocks).toContain(await fixture(file));
        }
    });

    it.each([
        ['inline links', LanguageSwitcher],
        ['dropdown', LanguageMenu],
    ])('%s render every language', (_, Switcher) => {
        page.props.lang = docsLang;
        const { container } = render(Switcher);
        expectSwitcher(container);
    });

    it('dropdown summarizes the current language', () => {
        page.props.lang = docsLang;
        const { container } = render(LanguageMenu);
        const span = container.querySelector('summary span');
        expect([span?.getAttribute('lang'), span?.textContent]).toEqual(['et', 'Eesti']);
    });

    it.each([LanguageSwitcher, LanguageMenu])('renders nothing for one language', (Switcher) => {
        page.props.lang = singleLanguage;
        const { container } = render(Switcher);
        expect(container.querySelector('nav')).toBeNull();
    });

    it('translates in components', () => {
        page.props.lang = docsLang;
        const { container } = render(Greeting, { props: { name: 'Mari', count: 3 } });
        expect(container.textContent).toBe('Tere, Mari! 3 õuna');
    });
});
