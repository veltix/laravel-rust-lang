import { render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import type { LangProps } from '../src/index';
import { useLang } from '../src/react';

let lang: LangProps;
vi.mock('@inertiajs/react', () => ({ usePage: () => ({ props: { lang } }) }));

function Greeting() {
    const { t, choice, locale } = useLang();
    return (
        <p>
            {t('hi', { name: 'mari' })} | {choice('apples', 2)} | {locale}
        </p>
    );
}

describe('useLang', () => {
    it('translates from the shared lang prop', () => {
        lang = {
            locale: 'et',
            fallback_locale: 'en',
            locales: ['et', 'en'],
            messages: { hi: 'Tere :Name', apples: { one: ':count õun', other: ':count õuna' } },
            alternates: [],
        };
        render(<Greeting />);
        expect(screen.getByText('Tere Mari | 2 õuna | et')).toBeTruthy();
    });
});

describe('useLang translated', () => {
    it('shows a translatable field in the current language', () => {
        lang = { locale: 'et', fallback_locale: 'en', locales: ['et', 'en'], messages: {}, alternates: [] };
        function Title() {
            const { translated } = useLang();
            return <h1>{translated({ en: 'Hi', et: 'Tere' })}</h1>;
        }
        render(<Title />);
        expect(screen.getByRole('heading').textContent).toBe('Tere');
    });
});

describe('useLang formatting', () => {
    it('formats with the shared locale and time zone', () => {
        lang = {
            locale: 'et',
            fallback_locale: 'en',
            locales: ['et', 'en'],
            messages: {},
            alternates: [],
            timezone: 'Europe/Tallinn',
        };
        function Price() {
            const { formatCurrency, formatDate } = useLang();
            return (
                <p>
                    {formatCurrency(1234.5, 'EUR')} | {formatDate('2026-12-06T22:30:00Z', 'medium')}
                </p>
            );
        }
        const { container } = render(<Price />);
        expect(container.textContent).toBe('1234,50\u00a0€ | 7. dets 2026');
    });
});
