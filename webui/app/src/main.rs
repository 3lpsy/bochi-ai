use bochi_ai_webui_provider_api::ApiProvider;
use bochi_ai_webui_routes::Route;
use dioxus::prelude::*;

fn main() {
    bochi_ai_webui_rum::install_panic_hook();
    dioxus::launch(|| {
        rsx! {
            ApiProvider {
                Router::<Route> {}
            }
        }
    });
}
