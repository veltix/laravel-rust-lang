import { useLang } from 'laravel-rust-lang/react';

export default function Greeting({ name, count }: { name: string; count: number }) {
    const { t, choice } = useLang();

    return (
        <p>
            {t('messages.welcome', { name })} {choice('messages.apples', count)}
        </p>
    );
}
