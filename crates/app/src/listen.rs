//! Window event listeners that go away with the component that added them.

use leptos::ev::EventDescriptor;
use leptos::prelude::*;
use wasm_bindgen::JsCast;

/// Listens to `event` on the window for as long as the current reactive
/// owner lives. Leptos' own `window_event_listener` leaves removal to the
/// caller; without it a listener outlives its component and keeps touching
/// signals that are already disposed.
pub fn on_window<E>(event: E, cb: impl Fn(E::EventType) + 'static)
where
    E: EventDescriptor + 'static,
    E::EventType: JsCast,
{
    let handle = window_event_listener(event, cb);
    on_cleanup(move || handle.remove());
}
