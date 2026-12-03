//! The data table: virtualized, sortable, filterable, with a sticky header
//! and sticky first columns.
//!
//! Rows have one fixed height and columns one fixed width, so which rows are
//! on screen follows from the scroll offset ([`virtual_window::window`]) and
//! the rows above and below are one spacer each. A 1,900-row table keeps
//! about 30 rows in the DOM and scrolls without the layout jumping.

pub mod columns;
pub mod filter;
pub mod sort;
pub mod virtual_window;

pub use columns::{Align, Column, ColumnGroup};
pub use sort::SortKey;

use columns::{distinct_groups, sticky_offsets, visible_columns};
use filter::filter_indices;
use leptos::prelude::*;
use sort::{next_sort, sort_indices, Dir, SortState};
use virtual_window::window;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::JsCast;

/// What the layout needs to know about a column, as plain data.
#[derive(Clone)]
struct Meta {
    label: &'static str,
    width: u32,
    sticky: bool,
    align: Align,
    sortable: bool,
}

/// A column as placed in the current view: its position in the column list,
/// its width and, for sticky columns, the `left` offset.
#[derive(Clone, PartialEq)]
struct Placed {
    index: usize,
    width: u32,
    left: Option<u32>,
}

/// One row's text for the filter: every searchable column, lowercase.
fn haystack<T>(columns: &[Column<T>], row: &T) -> String {
    let parts: Vec<String> = columns
        .iter()
        .filter_map(|c| c.search.as_ref().map(|f| f(row)))
        .collect();
    parts.join(" ").to_lowercase()
}

/// A table over `rows`.
///
/// * `on_row_click` gets the index of the clicked row in `rows` (not its
///   place on screen, which depends on sorting and filtering).
/// * `selected` is an index into `rows` too.
/// * Columns with a [`ColumnGroup`] get a tab strip above the table; columns
///   without one are always shown.
/// * The text filter matches every word, anywhere in the searchable columns.
#[component]
pub fn DataTable<T>(
    rows: Signal<Vec<T>>,
    columns: Vec<Column<T>>,
    #[prop(optional, into)] on_row_click: Option<Callback<usize>>,
    #[prop(optional, into)] selected: Signal<Option<usize>>,
    /// Row height in px. Rows must not grow past it (cells do not wrap).
    #[prop(default = 32.0)]
    row_h: f64,
    /// Extra rows rendered above and below the viewport.
    #[prop(default = 8)]
    overscan: usize,
    /// Accessible name of the table.
    #[prop(default = "Data table")]
    label: &'static str,
    /// Group shown first; `None` shows every column.
    #[prop(optional)]
    initial_group: Option<&'static str>,
    /// Text for a table with no rows at all.
    #[prop(optional, into)]
    empty_message: Option<String>,
) -> impl IntoView
where
    T: Send + Sync + 'static,
{
    let meta: Vec<Meta> = columns
        .iter()
        .map(|c| Meta {
            label: c.label,
            width: c.width,
            sticky: c.sticky,
            align: c.align,
            sortable: c.sort_key.is_some(),
        })
        .collect();
    let group_of: Vec<Option<ColumnGroup>> = columns.iter().map(|c| c.group).collect();
    let groups = distinct_groups(&group_of);
    let columns = StoredValue::new_local(columns);

    let active_group = RwSignal::new(initial_group);
    let filter = RwSignal::new(String::new());
    let sort = RwSignal::new(None::<SortState>);
    let scroll_top = RwSignal::new(0.0_f64);
    let viewport_h = RwSignal::new(600.0_f64);

    // Columns in view and where they sit.
    let layout = {
        let meta = meta.clone();
        Memo::new(move |_| {
            let shown = visible_columns(&group_of, active_group.get());
            let widths: Vec<u32> = shown.iter().map(|&i| meta[i].width).collect();
            let sticky: Vec<bool> = shown.iter().map(|&i| meta[i].sticky).collect();
            let lefts = sticky_offsets(&widths, &sticky);
            shown
                .iter()
                .zip(widths)
                .zip(lefts)
                .map(|((&index, width), left)| Placed { index, width, left })
                .collect::<Vec<_>>()
        })
    };

    // A sort on a column that a group switch hides would be invisible: drop it.
    Effect::new(move |_| {
        let shown = layout.get();
        if let Some(s) = sort.get_untracked() {
            if !shown.iter().any(|p| p.index == s.column) {
                sort.set(None);
            }
        }
    });

    // Filter text per row (depends on the rows only), then the rows to show,
    // as indices into `rows`, filtered and sorted.
    let haystacks = Memo::new(move |_| {
        rows.with(|rows| {
            columns.with_value(|cols| {
                rows.iter()
                    .map(|r| haystack(cols, r))
                    .collect::<Vec<String>>()
            })
        })
    });
    let order = Memo::new(move |_| {
        let kept = haystacks.with(|h| filter.with(|q| filter_indices(h, q)));
        let Some(SortState { column, dir }) = sort.get() else {
            return kept;
        };
        let keys = rows.with(|rows| {
            columns.with_value(
                |cols| match cols.get(column).and_then(|c| c.sort_key.clone()) {
                    Some(key) => rows.iter().map(|r| key(r)).collect::<Vec<SortKey>>(),
                    None => Vec::new(),
                },
            )
        });
        sort_indices(kept, &keys, dir)
    });
    let in_view = Memo::new(move |_| {
        window(
            scroll_top.get(),
            viewport_h.get(),
            row_h,
            order.with(Vec::len),
            overscan,
        )
    });

    // Measure the scroll box, and keep measuring: it grows and shrinks with the
    // number of rows and with the window.
    let scroller = NodeRef::<leptos::html::Div>::new();
    let observer = StoredValue::new_local(None::<(web_sys::ResizeObserver, Closure<dyn FnMut()>)>);
    Effect::new(move |_| {
        let Some(el) = scroller.get() else { return };
        viewport_h.set(f64::from(el.client_height()));
        let on_resize = Closure::<dyn FnMut()>::new(move || {
            if let Some(el) = scroller.get_untracked() {
                viewport_h.set(f64::from(el.client_height()));
            }
        });
        if let Ok(o) = web_sys::ResizeObserver::new(on_resize.as_ref().unchecked_ref()) {
            o.observe(&el);
            observer.set_value(Some((o, on_resize)));
        }
    });
    on_cleanup(move || {
        if let Some((o, _)) = observer.try_update_value(Option::take).flatten() {
            o.disconnect();
        }
    });

    // A new filter or sort starts from the top.
    Effect::new(move |_| {
        filter.track();
        sort.track();
        if let Some(el) = scroller.get_untracked() {
            el.set_scroll_top(0);
        }
        scroll_top.set(0.0);
    });

    let clickable = on_row_click.is_some();
    let empty_message = empty_message.unwrap_or_else(|| "Nothing to show.".to_string());

    let tabs = (!groups.is_empty()).then(|| {
        let buttons = groups
            .into_iter()
            .map(|g| {
                view! {
                    <button type="button" aria-pressed=move || (active_group.get() == Some(g.id)).to_string() on:click=move |_| active_group.set(Some(g.id))>
                        {g.label}
                    </button>
                }
            })
            .collect_view();
        view! {
            <div class="table-groups" data-table-groups role="group" aria-label="Columns shown">
                <button type="button" aria-pressed=move || active_group.get().is_none().to_string() on:click=move |_| active_group.set(None)>
                    "All"
                </button>
                {buttons}
            </div>
        }
    });

    let header = {
        let meta = meta.clone();
        move || {
            layout
                .get()
                .into_iter()
                .map(|Placed { index, left, .. }| {
                    let m = meta[index].clone();
                    let sort_attr = move || {
                        m.sortable.then(|| match sort.get() {
                            Some(SortState { column, dir: Dir::Asc }) if column == index => "ascending",
                            Some(SortState { column, dir: Dir::Desc }) if column == index => "descending",
                            _ => "none",
                        })
                    };
                    let indicator = move || match sort.get() {
                        Some(SortState { column, dir: Dir::Asc }) if column == index => " ▲",
                        Some(SortState { column, dir: Dir::Desc }) if column == index => " ▼",
                        _ => "",
                    };
                    let m = meta[index].clone();
                    let label = if m.sortable {
                        view! {
                            <button type="button" class="th-btn" on:click=move |_| sort.update(|s| *s = next_sort(*s, index))>
                                {m.label}
                                <span class="sort-mark" aria-hidden="true">{indicator}</span>
                            </button>
                        }
                        .into_any()
                    } else {
                        m.label.into_any()
                    };
                    view! {
                        <th
                            scope="col"
                            class:sticky=left.is_some()
                            class:num=m.align == Align::Right
                            style=left.map(|l| format!("left:{l}px")).unwrap_or_default()
                            aria-sort=sort_attr
                        >
                            {label}
                        </th>
                    }
                })
                .collect_view()
        }
    };

    let col_widths = move || {
        layout.with(|l| {
            l.iter()
                .map(|p| view! { <col style=format!("width:{}px", p.width)/> }.into_any())
                .collect_view()
        })
    };
    let table_width = move || {
        format!(
            "width:{}px",
            layout.with(|l| l.iter().map(|p| p.width).sum::<u32>())
        )
    };

    let body = move || {
        let placed = layout.get();
        let n_cols = placed.len();
        let total = order.with(Vec::len);
        if total == 0 {
            let filtering = filter.with(|q| !q.trim().is_empty());
            let has_rows = rows.with(|r| !r.is_empty());
            let text = if has_rows && filtering {
                format!("No rows match “{}”.", filter.get_untracked().trim())
            } else {
                empty_message.clone()
            };
            let clear = (has_rows && filtering).then(|| view! { <button type="button" class="btn-link" on:click=move |_| filter.set(String::new())>"Clear filter"</button> });
            return view! {
                <tr class="table-empty" data-empty>
                    <td colspan=n_cols.max(1).to_string()>{text} " " {clear}</td>
                </tr>
            }
            .into_any();
        }
        let range = in_view.get();
        let spacer = |count: usize| {
            (count > 0).then(|| {
                let height = count as f64 * row_h;
                view! { <tr class="spacer" aria-hidden="true" style=format!("height:{height}px")><td colspan=n_cols.to_string()></td></tr> }
            })
        };
        let shown: Vec<(usize, usize)> = order.with(|o| {
            o[range.clone()]
                .iter()
                .copied()
                .enumerate()
                .map(|(i, orig)| (range.start + i, orig))
                .collect()
        });
        let row_views = rows.with(|rows| {
            columns.with_value(|cols| {
                shown
                    .into_iter()
                    .map(|(position, orig)| {
                        let cells = placed
                            .iter()
                            .map(|p| {
                                let col = &cols[p.index];
                                view! {
                                    <td
                                        class:sticky=p.left.is_some()
                                        class:num=col.align == Align::Right
                                        style=p.left.map(|l| format!("left:{l}px")).unwrap_or_default()
                                    >
                                        {(col.cell)(&rows[orig])}
                                    </td>
                                }
                            })
                            .collect_view();
                        view! {
                            <tr
                                data-row=orig.to_string()
                                aria-rowindex=(position + 2).to_string()
                                aria-selected=move || (selected.get() == Some(orig)).to_string()
                                class:clickable=clickable
                                tabindex=clickable.then_some("0")
                                style=format!("height:{row_h}px")
                                on:click=move |_| {
                                    if let Some(cb) = on_row_click {
                                        cb.run(orig);
                                    }
                                }
                                on:keydown=move |event: web_sys::KeyboardEvent| {
                                    if matches!(event.key().as_str(), "Enter" | " ") {
                                        if let Some(cb) = on_row_click {
                                            event.prevent_default();
                                            cb.run(orig);
                                        }
                                    }
                                }
                            >
                                {cells}
                            </tr>
                        }
                    })
                    .collect_view()
            })
        });
        view! { {spacer(range.start)} {row_views} {spacer(total - range.end)} }.into_any()
    };

    view! {
        <div class="table-wrap" data-table>
            <div class="table-toolbar">
                <input
                    class="table-filter"
                    type="search"
                    data-table-filter
                    placeholder="Filter…"
                    aria-label="Filter rows"
                    autocomplete="off"
                    spellcheck="false"
                    prop:value=move || filter.get()
                    on:input=move |event| filter.set(event_target_value(&event))
                />
                {tabs}
                <span class="table-count" data-table-count aria-live="polite">
                    {move || format!("{} of {} rows", order.with(Vec::len), rows.with(Vec::len))}
                </span>
            </div>
            <div
                class="table-scroll"
                data-table-scroll
                node_ref=scroller
                tabindex="0"
                role="region"
                aria-label=label
                on:scroll=move |_| {
                    if let Some(el) = scroller.get_untracked() {
                        scroll_top.set(f64::from(el.scroll_top()));
                    }
                }
            >
                <table
                    class="data-table"
                    style=table_width
                    aria-label=label
                    aria-rowcount=move || (order.with(Vec::len) + 1).to_string()
                >
                    <colgroup>{col_widths}</colgroup>
                    <thead>
                        <tr>{header}</tr>
                    </thead>
                    <tbody>{body}</tbody>
                </table>
            </div>
        </div>
    }
}
