import { expect, it, vi } from 'vitest';

vi.mock('@inertiajs/vue3', () => ({ usePage: () => ({ props: {} }) }));

it('returns the key when the page has no lang prop', async () => {
    const { useLang } = await import('../src/vue');
    expect(useLang().value.t('x')).toBe('x');
});
