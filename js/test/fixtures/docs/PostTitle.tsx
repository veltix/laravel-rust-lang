import { useLang } from 'laravel-rust-lang/react';
import type { Translated } from 'laravel-rust-lang';

export default function PostTitle({ post }: { post: { title: Translated } }) {
    const { translated } = useLang();

    return <h1>{translated(post.title)}</h1>;
}
