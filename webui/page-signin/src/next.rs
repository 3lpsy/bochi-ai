/// The validated `next` of the current sign-in URL, where the console returns after sign-in.
pub(crate) fn requested() -> Option<String> {
    let search = web_sys::window()?.location().search().ok()?;
    bochi_ai_webui_paths::return_path(&search)
}
