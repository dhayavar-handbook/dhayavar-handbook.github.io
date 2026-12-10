//! Sharing a build: the link, the export code, and importing a pasted code or link.

use dhayavar_game_logic::calc_state::CalcState;
use dhayavar_game_logic::codec::{encode_build, CodecError};
use dhayavar_model::Dataset;
use leptos::prelude::*;
use std::rc::Rc;

fn copy_to_clipboard(text: &str) {
    // A refused copy (no permission, insecure page) leaves the text in its box to copy by hand.
    let _ = window().navigator().clipboard().write_text(text);
}

fn import_error_text(e: &CodecError) -> &'static str {
    match e {
        CodecError::Empty => "Paste a build code or a link first.",
        CodecError::NotBase64 | CodecError::NotJson => "That text is not a build code or a link with one.",
    }
}

#[component]
pub fn ShareCard(state: RwSignal<CalcState>, ds: Rc<Dataset>) -> impl IntoView {
    let ds = StoredValue::new_local(ds);
    let link = move || {
        let origin = window().location().origin().unwrap_or_default();
        format!("{origin}/calculator/{}", state.with(|s| s.to_query()))
    };
    let code = move || state.with(|s| encode_build(&s.payload));
    let copied = RwSignal::new(None::<&'static str>);
    let show_export = RwSignal::new(false);
    let import_text = RwSignal::new(String::new());
    let import_error = RwSignal::new(None::<&'static str>);
    view! {
        <section class="card calc-share" data-share-card>
            <h2>"Share"</h2>
            <p>
                <input type="text" readonly data-share-link aria-label="Link to this build" prop:value=link/>
                " "
                <button type="button" data-share="copy-link" on:click=move |_| { copy_to_clipboard(&link()); copied.set(Some("Link copied")); }>"Copy link"</button>
            </p>
            <p>
                <button type="button" data-share="export" aria-expanded=move || show_export.get().to_string() on:click=move |_| show_export.update(|v| *v = !*v)>"Export"</button>
            </p>
            {move || show_export.get().then(|| view! {
                <div data-share-export>
                    <textarea readonly rows="4" data-share-code aria-label="Build code" prop:value=code></textarea>
                    <button type="button" data-share="copy-code" on:click=move |_| { copy_to_clipboard(&code()); copied.set(Some("Code copied")); }>"Copy code"</button>
                </div>
            })}
            {move || copied.get().map(|m| view! { <p class="status" data-share-status role="status">{m}</p> })}
            <h3>"Import"</h3>
            <textarea rows="3" data-share="import-box" placeholder="Paste a build code or a link…" aria-label="Build code or link to import"
                prop:value=move || import_text.get() on:input=move |e| import_text.set(event_target_value(&e))></textarea>
            <button type="button" data-share="import"
                on:click=move |_| {
                    let text = import_text.get_untracked();
                    let mut result = Ok(());
                    state.update(|s| result = ds.with_value(|ds| s.import(&text, ds)));
                    match result {
                        Ok(()) => { import_error.set(None); import_text.set(String::new()); }
                        Err(e) => import_error.set(Some(import_error_text(&e))),
                    }
                }>"Import"</button>
            {move || import_error.get().map(|m| view! { <p class="status-error" data-import-error role="alert">{m}</p> })}
        </section>
    }
}
