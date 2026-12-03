//! The list + detail pattern shared by Items, Monsters, NPCs and Conditions.
//!
//! One URL per entity (`/items/iron_sword`) serves two views of it: a
//! **drawer** beside the list, and a **full page** that replaces the list.
//! Which one shows is UI state, not part of the URL, so a shared link and the
//! prerendered page for that URL are the same page.
//!
//! * Clicking a row navigates to the entity's URL and opens the drawer.
//! * "Open full page" switches the same URL to the full page.
//! * Following a link straight to an entity (nobody saw the list first)
//!   starts as the full page.
//! * An id that is not in the data shows a not-found page, never a drawer.
//!
//! The list is mounted once and stays mounted behind the drawer and the full
//! page (hidden, not removed), so its scroll position and sort survive.

use crate::router::use_router;
use dhayavar_game_logic::routes::Route;
use leptos::prelude::*;
use std::rc::Rc;

/// Is there an entity with this id?
pub type KnownFn = Rc<dyn Fn(&str) -> bool>;
/// The content for the entity with this id (only called when it is known).
pub type DetailFn = Rc<dyn Fn(String) -> AnyView>;

/// The id of the entity the URL points at, within the enclosing
/// [`DetailRoute`]; provided so the list can mark its selected row.
#[derive(Clone, Copy)]
struct DetailId(Memo<Option<String>>);

/// The id in the URL (`Some("wolf")` at `/monsters/wolf`), or `None` on the
/// list. Use inside a [`DetailRoute`]; outside one it is always `None`.
pub fn use_detail_id() -> Signal<Option<String>> {
    match use_context::<DetailId>() {
        Some(DetailId(id)) => id.into(),
        None => Signal::stored(None),
    }
}

/// A list page with detail pages at `list.detail(id)`. `children` is the list
/// view; its rows should navigate to the entity's URL (for example with
/// `router.navigate(&Route::Items.detail(id).unwrap().path())`).
#[component]
pub fn DetailRoute(
    /// The list route, such as `Route::Items`.
    list: Route,
    /// Name of the list for headings and the way back ("Items").
    #[prop(into)]
    list_label: String,
    known: KnownFn,
    detail: DetailFn,
    children: Children,
) -> impl IntoView {
    let router = use_router();
    let list_path = list.path();

    let id = {
        let list = list.clone();
        Memo::new(move |_| {
            router
                .route()
                .filter(|r| r.list() == list)
                .and_then(|r| r.id().map(str::to_string))
        })
    };
    provide_context(DetailId(id));

    // The callbacks are not `Send`; a local stored value is a handle that is.
    let known = StoredValue::new_local(known);
    let detail = StoredValue::new_local(detail);

    // Full page or drawer. A link straight to an entity starts as the full
    // page; going back to the list resets to the drawer for the next row. An
    // unknown id is always the full page (a not-found page).
    let full = RwSignal::new(id.get_untracked().is_some());
    Effect::new(move |_| {
        if id.get().is_none() {
            full.set(false);
        }
    });
    let shows_full_page = Memo::new(move |_| {
        id.get()
            .is_some_and(|id| full.get() || !known.with_value(|k| k(&id)))
    });

    let drawer_ref = NodeRef::<leptos::html::Aside>::new();
    Effect::new(move |_| {
        if let Some(drawer) = drawer_ref.get() {
            let _ = drawer.focus();
        }
    });

    let body = {
        let list_path = list_path.clone();
        let list_label = list_label.clone();
        move || {
            let id = id.get()?;
            let back = list_path.clone();
            Some(if shows_full_page.get() {
                let content = if known.with_value(|k| k(&id)) {
                    detail.with_value(|d| d(id.clone()))
                } else {
                    view! {
                        <h1>"Not found"</h1>
                        <p>"There is no entry " <code>{id.clone()}</code> " in " {list_label.clone()} "."</p>
                    }
                    .into_any()
                };
                view! {
                    <article class="detail-full" data-detail-full>
                        <p class="detail-bar">
                            <a class="btn-link" data-detail-close href=back>"← Back to " {list_label.clone()}</a>
                        </p>
                        {content}
                    </article>
                }
                .into_any()
            } else {
                let close_to = back.clone();
                view! {
                    <aside
                        class="drawer"
                        data-drawer
                        node_ref=drawer_ref
                        tabindex="-1"
                        aria-label=format!("{list_label} details")
                        on:keydown=move |event: web_sys::KeyboardEvent| {
                            if event.key() == "Escape" {
                                router.navigate(&close_to);
                            }
                        }
                    >
                        <p class="detail-bar">
                            <a class="btn-link" data-detail-close href=back>"Close"</a>
                            <button type="button" class="btn-link" data-detail-expand on:click=move |_| full.set(true)>
                                "Open full page"
                            </button>
                        </p>
                        <div class="detail-body">{detail.with_value(|d| d(id))}</div>
                    </aside>
                }
                .into_any()
            })
        }
    };

    view! {
        <div class="detail" class:has-drawer=move || id.get().is_some() && !shows_full_page.get()>
            <div
                class="detail-list"
                data-list
                class:is-hidden=move || shows_full_page.get()
                aria-hidden=move || shows_full_page.get().then_some("true")
            >
                {children()}
            </div>
            {body}
        </div>
    }
}
