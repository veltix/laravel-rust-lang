import { get } from 'svelte/store';
import { expect, it, vi } from 'vitest';

vi.mock('@inertiajs/svelte', async () => await import('./fixtures/inertia-page-empty.svelte'));

it('does not throw on import or use when the page has no lang prop', async () => {
    const { lang, t } = await import('../src/svelte.svelte');
    expect(get(t)('x')).toBe('x');
    expect(get(lang).locale).toBe('');
});
