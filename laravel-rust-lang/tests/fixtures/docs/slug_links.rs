use laravel_rust_lang::{LangConfig, route};

// The language a post's links use: the current one when the post has a slug in it, else the
// default language, else any language it has a slug in. `None` for a post without slugs.
fn link_locale(post: &Post) -> Option<String> {
    let current = laravel_rust_lang::locale();
    let default = laravel::config().section::<LangConfig>().default_locale.clone();
    [current, default]
        .into_iter()
        .find(|locale| post.slug.has(locale))
        .or_else(|| post.slug.iter().next().map(|(locale, _)| locale.to_owned()))
}

fn post_url(post: &Post) -> laravel::Result<Option<String>> {
    link_locale(post)
        .map(|locale| route!(show, post, locale = locale))
        .transpose()
}
