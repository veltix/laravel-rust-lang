import { choice, t } from 'laravel-rust-lang/react';

export default function Home({ count }: { count: number }) {
    return (
        <p>
            {t('Welcome')} {t("Hello :name", { name: 'Ann' })} {choice('shop.items', count)}
            {t(`shop.cart.${count ? 'full' : 'empty'}`)} {t(`shop.title`)}
        </p>
    );
}
