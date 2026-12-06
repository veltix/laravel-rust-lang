use laravel::model::{Changes, Column, Draft, Hooks, model};
use laravel_rust_lang::Translations;
use laravel_rust_lang::slug::{Sluggable, generate_on_create, generate_on_update};

#[model(hooks)]
pub struct Article {
    pub id: i64,
    pub title: Translations,
    pub slug: Translations,
}

impl Sluggable for Article {
    fn source() -> Column<Self, Translations> {
        Article::title
    }

    fn slug() -> Column<Self, Translations> {
        Article::slug
    }

    fn slugs(&self) -> &Translations {
        &self.slug
    }

    fn slugs_mut(&mut self) -> &mut Translations {
        &mut self.slug
    }
}

impl Hooks for Article {
    async fn creating(draft: &mut Draft<Self>) -> laravel::Result<()> {
        generate_on_create(draft).await?;
        // ... the model's own work
        Ok(())
    }

    async fn updating(&mut self, changes: &Changes<Self>) -> laravel::Result<()> {
        generate_on_update(self, changes).await?;
        // ... the model's own work
        Ok(())
    }
}
