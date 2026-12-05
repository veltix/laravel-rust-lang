import { useLang } from 'laravel-rust-lang/react';

export default function LanguageMenu() {
    const { t, alternates } = useLang();
    const current = alternates.find((alternate) => alternate.active);

    if (alternates.length < 2 || !current) {
        return null;
    }

    return (
        <nav aria-label={t('Language')} className="relative text-sm">
            <details>
                <summary className="cursor-pointer rounded-md px-3 py-1.5 text-zinc-900 hover:bg-zinc-100 dark:text-white dark:hover:bg-zinc-800">
                    <span lang={current.locale}>{current.name}</span>
                </summary>
                <ul className="absolute right-0 z-10 mt-1 min-w-36 rounded-md border border-zinc-200 bg-white py-1 shadow-lg dark:border-zinc-700 dark:bg-zinc-900">
                    {alternates.map(({ locale, name, url, active }) => (
                        <li key={locale}>
                            <a
                                href={url}
                                hrefLang={locale}
                                lang={locale}
                                aria-current={active ? 'page' : undefined}
                                className={
                                    active
                                        ? 'block px-3 py-1.5 font-semibold text-zinc-900 dark:text-white'
                                        : 'block px-3 py-1.5 text-zinc-700 hover:bg-zinc-100 dark:text-zinc-200 dark:hover:bg-zinc-800'
                                }
                            >
                                {name}
                            </a>
                        </li>
                    ))}
                </ul>
            </details>
        </nav>
    );
}
