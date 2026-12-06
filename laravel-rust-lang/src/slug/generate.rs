//! Filling a model's per-language slugs from a translatable column.

use laravel::db;
use laravel::model::{Changes, Column, Draft, Model};
use laravel::routing::RouteModel;

use super::slugify;
use crate::{TranslatedColumn, Translations};

/// What an update does to a slug whose source text changed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OnUpdate {
    /// Keep published slugs, so links keep working; only fill languages without a slug.
    #[default]
    Keep,
    /// Also regenerate the slug of each language whose source text changed.
    Regenerate,
}

/// A model with a slug per language, generated from another translatable column.
///
/// `#[sluggable(from = title)]` above `#[model]` implements it, along with the hooks that fill the
/// slugs. A model with its own `#[model(hooks)]` implements it by hand and calls
/// [`generate_on_create`] and [`generate_on_update`] from its hooks:
///
/// ```ignore
/// impl Sluggable for Post {
///     fn source() -> Column<Self, Translations> { Post::title }
///     fn slug() -> Column<Self, Translations> { Post::slug }
///     fn slugs(&self) -> &Translations { &self.slug }
///     fn slugs_mut(&mut self) -> &mut Translations { &mut self.slug }
/// }
/// ```
pub trait Sluggable: Model + RouteModel {
    /// What an update does to the slugs of languages whose source text changed.
    const ON_UPDATE: OnUpdate = OnUpdate::Keep;

    /// The route parameter that holds the slug, such as `post` for `/blog/{post:slug}`. Defaults to
    /// the model's `RouteModel::PARAMETER`.
    const SLUG_PARAMETER: &'static str = <Self as RouteModel>::PARAMETER;

    /// The text whose slug a language gets when its source text has no letters or digits, such as
    /// a title of `"!!!"`. `None` (the default) leaves that language without a slug.
    const SLUG_FALLBACK: Option<&'static str> = None;

    /// Words that generated slugs never equal, such as `create` when `/posts/create` is a route;
    /// a title of `"Create"` gets `create-2`. Compared with the slug case-insensitively, after
    /// slugifying the word. Slugs set explicitly are stored as given.
    const RESERVED_SLUGS: &'static [&'static str] = &[];

    /// The column the slugs are made from.
    fn source() -> Column<Self, Translations>;

    /// The column that holds the slugs.
    fn slug() -> Column<Self, Translations>;

    /// The model's slugs.
    fn slugs(&self) -> &Translations;

    /// The model's slugs, for changing them.
    fn slugs_mut(&mut self) -> &mut Translations;
}

/// Fills the slug of each language that has source text and no slug yet, for a `creating` hook.
///
/// # Errors
///
/// Fails when the query that checks a slug is free fails.
pub async fn generate_on_create<M: Sluggable>(draft: &mut Draft<M>) -> laravel::Result<()> {
    let source = draft.get(M::source()).cloned().unwrap_or_default();
    let mut slugs = draft.get(M::slug()).cloned().unwrap_or_default();
    fill::<M>(&source, &mut slugs, |_| false, None).await?;
    draft.set(M::slug(), slugs);
    Ok(())
}

/// Fills the slugs of languages that gained source text, and with [`OnUpdate::Regenerate`]
/// regenerates those whose source text changed, for an `updating` hook.
///
/// A slug the same update sets is kept.
///
/// # Errors
///
/// Fails when the query that checks a slug is free fails.
pub async fn generate_on_update<M: Sluggable>(model: &mut M, changes: &Changes<M>) -> laravel::Result<()> {
    if !changes.has(M::source()) {
        return Ok(());
    }
    let old_source = changes.old(M::source());
    let old_slugs = changes.old(M::slug());
    let source = changes.new(M::source()).clone();
    let mut slugs = model.slugs().clone();
    let set_by_update = slugs.clone();
    let regenerate = |locale: &str| {
        M::ON_UPDATE == OnUpdate::Regenerate
            && old_source.get_in(locale) != source.get_in(locale)
            && old_slugs.get_in(locale) == set_by_update.get_in(locale)
    };
    let key = changes.old(M::META.key).clone();
    fill::<M>(&source, &mut slugs, regenerate, Some(key)).await?;
    *model.slugs_mut() = slugs;
    Ok(())
}

async fn fill<M: Sluggable>(
    source: &Translations,
    slugs: &mut Translations,
    regenerate: impl Fn(&str) -> bool,
    except: Option<<M as Model>::Key>,
) -> laravel::Result<()> {
    for (locale, text) in source.iter() {
        if text.is_empty() || (slugs.has(locale) && !regenerate(locale)) {
            continue;
        }
        let mut base = slugify(text);
        if base.is_empty() {
            base = M::SLUG_FALLBACK.map(slugify).unwrap_or_default();
        }
        if base.is_empty() {
            continue;
        }
        let slug = unique_slug::<M>(&base, locale, except.clone()).await?;
        slugs.set(locale, slug);
    }
    Ok(())
}

/// `base`, or `base-2`, `base-3`… whichever no other row uses as its `locale` slug and isn't
/// one of [`Sluggable::RESERVED_SLUGS`].
///
/// `except` is the key of the row being updated, whose own slug doesn't count.
///
/// # Errors
///
/// Fails when the query that checks a slug is free fails.
pub async fn unique_slug<M: Sluggable>(
    base: &str,
    locale: &str,
    except: Option<<M as Model>::Key>,
) -> laravel::Result<String> {
    let mut candidate = base.to_owned();
    let mut suffix = 1_u64;
    while reserved::<M>(&candidate) || taken::<M>(&candidate, locale, except.clone()).await? {
        suffix += 1;
        candidate = format!("{base}-{suffix}");
    }
    Ok(candidate)
}

fn reserved<M: Sluggable>(slug: &str) -> bool {
    M::RESERVED_SLUGS
        .iter()
        .any(|word| slugify(word).eq_ignore_ascii_case(slug))
}

async fn taken<M: Sluggable>(slug: &str, locale: &str, except: Option<<M as Model>::Key>) -> laravel::Result<bool> {
    db::table(M::META.table)
        .when_some(M::META.connection, |query, connection| query.connection(connection))
        .filter(M::slug().locale(locale).eq(slug))
        .when_some(except, |query, key| query.filter(M::META.key.ne(key)))
        .exists()
        .await
}
