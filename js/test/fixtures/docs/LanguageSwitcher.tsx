import { useLang } from 'laravel-rust-lang/react';

export default function LanguageSwitcher() {
    const { t, alternates } = useLang();

    if (alternates.length < 2) {
        return null;
    }

    return (
        <nav aria-label={t('Language')}>
            <ul className="flex gap-3 text-sm">
                {alternates.map(({ locale, name, url, active }) => (
                    <li key={locale}>
                        <a
                            href={url}
                            hrefLang={locale}
                            lang={locale}
                            aria-current={active ? 'page' : undefined}
                            className={
                                active
                                    ? 'font-semibold text-zinc-900 underline underline-offset-4 dark:text-white'
                                    : 'text-zinc-600 hover:text-zinc-900 dark:text-zinc-300 dark:hover:text-white'
                            }
                        >
                            {name}
                        </a>
                    </li>
                ))}
            </ul>
        </nav>
    );
}
