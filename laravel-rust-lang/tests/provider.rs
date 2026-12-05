mod support;

use laravel::testing::prelude::*;

#[laravel::test(app = support::create)]
async fn the_provider_boots(app: Application) {
    app.get("/up").await.assert_ok();
}
