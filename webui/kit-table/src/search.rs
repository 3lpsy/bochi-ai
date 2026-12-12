use dioxus::prelude::*;

/// Applies typed search text after a short pause and returns to the first page. Pass an `input`
/// from `use_query_state` so the applied text starts from the URL; Back/Forward syncs keep `page`.
pub fn use_search(input: Signal<String>, mut page: Signal<usize>) -> ReadSignal<String> {
    let mut applied = use_signal(|| input.peek().clone());
    use_resource(move || {
        let value = input();
        let from_url = super::query::take_url_sync(&input);
        async move {
            if *applied.peek() != value {
                if !from_url {
                    #[cfg(target_arch = "wasm32")]
                    gloo_timers::future::TimeoutFuture::new(200).await;
                    page.set(1);
                }
                applied.set(value);
            }
        }
    });
    applied.into()
}
