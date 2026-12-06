use std::collections::BTreeMap;

use laravel::model::update;
use laravel::validation::Valid;
use laravel_rust_lang::{Translations, rules};

#[laravel::input]
#[validate(anyone)]
pub struct PostChanges {
    #[validate(required, rules::required_default_locale().max_length(255), rules::known_locales())]
    title: BTreeMap<String, Option<String>>,
}

pub async fn update(mut post: Post, Valid(changes): Valid<PostChanges>) -> laravel::Result<()> {
    let title = merged(post.title.clone(), changes.title);
    update!(post { title }).await?;
    Ok(())
}

// A blank input arrives as `None` and clears that language; a language left out keeps its text.
// The rules above reject a blank or missing default language, so an edit can't clear it.
fn merged(mut translations: Translations, changes: BTreeMap<String, Option<String>>) -> Translations {
    for (locale, text) in changes {
        match text {
            Some(text) => {
                translations.set(locale, text);
            }
            None => translations.remove(&locale),
        }
    }
    translations
}
