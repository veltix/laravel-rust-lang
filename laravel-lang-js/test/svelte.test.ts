import { render, screen } from '@testing-library/svelte';
import { flushSync } from 'svelte';
import { describe, expect, it, vi } from 'vitest';

import Greeting from './fixtures/Greeting.svelte';
import { initial, page } from './fixtures/inertia-page.svelte';

vi.mock('@inertiajs/svelte', async () => await import('./fixtures/inertia-page.svelte'));

describe('svelte adapter', () => {
    it('translates from the shared lang prop and reacts to changes', async () => {
        render(Greeting);
        expect(screen.getByText('Tere Mari | 2 õuna | et')).toBeTruthy();

        page.props.lang = {
            ...initial,
            locale: 'en',
            messages: { hi: 'Hello :Name', apples: { one: ':count apple', other: ':count apples' } },
        };
        flushSync();
        expect(await screen.findByText('Hello Mari | 2 apples | en')).toBeTruthy();
    });
});
