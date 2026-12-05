import { t } from 'laravel-rust-lang/react';

export default function Home() {
    return <p>{t('Welcome')} {t('shop.title')} {t('shop.missing')} {t('shop.greeting')}</p>;
}
