use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("articles", |table| {
            table.id();
            table.json("name");
            table.json("slug");
            table.boolean("touched").default(false);
        })
        .await
}
