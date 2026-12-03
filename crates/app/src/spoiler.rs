//! First-visit spoiler gate: a full-screen dialog that must be acknowledged.
//!
//! The gate is an overlay added by script over content that is already in
//! the DOM (nothing is hidden, so crawlers and screen-reader users see the
//! same page). The acknowledgement is kept in `localStorage`; where storage
//! throws (blocked cookies, some private modes) it is kept in memory for the
//! rest of the page's life instead, so the gate never crashes the app.

use leptos::prelude::*;
use std::cell::Cell;

/// `localStorage` key of the acknowledgement. The `v1` is the gate's text
/// version: bump it to ask returning visitors again.
pub const ACK_KEY: &str = "at-spoiler-ack-v1";

thread_local! {
    /// Fallback acknowledgement for when storage is unavailable.
    static MEMORY_ACK: Cell<bool> = const { Cell::new(false) };
}

fn storage() -> Option<web_sys::Storage> {
    window().local_storage().ok().flatten()
}

/// Has this visitor acknowledged the gate? Storage wins when it works;
/// memory is only consulted when storage cannot be used.
pub fn is_acknowledged() -> bool {
    match storage().map(|s| s.get_item(ACK_KEY)) {
        Some(Ok(value)) => value.is_some(),
        _ => MEMORY_ACK.with(Cell::get),
    }
}

/// Records the acknowledgement; falls back to memory if storage refuses.
pub fn acknowledge() {
    let stored = storage()
        .map(|s| s.set_item(ACK_KEY, "1").is_ok())
        .unwrap_or(false);
    if !stored {
        MEMORY_ACK.with(|m| m.set(true));
    }
}

/// The gate. Renders nothing for a visitor who has acknowledged it.
#[component]
pub fn SpoilerGate() -> impl IntoView {
    let open = RwSignal::new(!is_acknowledged());
    let button = NodeRef::<leptos::html::Button>::new();

    // Move focus into the dialog as soon as it is on the page.
    Effect::new(move |_| {
        if let Some(b) = button.get() {
            let _ = b.focus();
        }
    });

    let dismiss = move |_| {
        acknowledge();
        open.set(false);
    };
    // The button is the only control in the dialog, so keeping Tab on it is a
    // complete focus trap.
    let trap = move |event: web_sys::KeyboardEvent| {
        if event.key() == "Tab" {
            event.prevent_default();
            if let Some(b) = button.get() {
                let _ = b.focus();
            }
        }
    };

    view! {
        <Show when=move || open.get()>
            <div
                class="gate"
                data-spoiler-gate
                role="dialog"
                aria-modal="true"
                aria-labelledby="gate-title"
                aria-describedby="gate-text"
                on:keydown=trap
            >
                <div class="gate-box">
                    <h2 id="gate-title">"SPOILER WARNING"</h2>
                    <p id="gate-text">
                        "This site is a reference for Andor's Trail and spoils the game: quest stages and endings, \
                         who starts and finishes them, where things are found and which characters can turn on you. \
                         If you would rather discover the game for yourself, play first and come back later."
                    </p>
                    <button node_ref=button class="btn btn-accent" on:click=dismiss>
                        "I understand, show me everything"
                    </button>
                </div>
            </div>
        </Show>
    }
}
