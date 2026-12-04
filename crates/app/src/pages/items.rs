//! `/items` and `/items/<id>`: category tabs over a stat table, with the
//! item in a drawer or on a full page.

use super::common::{actor_link, effects_view, nz, percent, qty_range, with_data};
use crate::detail::{use_detail_id, DetailRoute};
use crate::icon::Icon;
use crate::router::use_router;
use crate::table::{Column, ColumnGroup, DataTable, SortKey};
use dhayavar_game_logic::cost::{item_cost, with_modifier, BUY_MARKUP, SELL_MODIFIER};
use dhayavar_game_logic::effects::{describe, Perspective};
use dhayavar_game_logic::routes::Route;
use dhayavar_model::{Dataset, Item, ItemCategory};
use leptos::prelude::*;
use std::rc::Rc;

const COMBAT: ColumnGroup = ColumnGroup { id: "combat", label: "Combat" };
const RESIST: ColumnGroup = ColumnGroup { id: "resist", label: "Resist / Max" };
const ECONOMY: ColumnGroup = ColumnGroup { id: "economy", label: "Economy" };

/// The category whose items get their own columns instead of the stat table.
const POTION: &str = "potion";

/// One table row: everything a column shows, computed once. Zero stats are
/// NaN, which the table draws as a dash and sorts last.
#[derive(Clone, PartialEq)]
struct ItemRow {
    id: String,
    name: String,
    icon: Option<String>,
    category: String,
    category_name: String,
    damage: String,
    damage_max: f64,
    attack_chance: f64,
    attack_cost: f64,
    critical_chance: f64,
    critical_multiplier: f64,
    block_chance: f64,
    max_hp: f64,
    max_ap: f64,
    damage_resistance: f64,
    move_cost: f64,
    use_cost: f64,
    reequip_cost: f64,
    price: f64,
    buy: f64,
    sell: f64,
    /// Sentences of the "when used" effect.
    effect: String,
}

fn row_of(item: &Item, ds: &Dataset) -> ItemRow {
    let stats = item.effects.equip.as_ref().map(|e| e.stats.clone()).unwrap_or_default();
    let cost = item_cost(item);
    let (dmin, dmax) = (i64::from(stats.damage_min), i64::from(stats.damage_max));
    let used = item
        .effects
        .use_
        .as_ref()
        .map(|_| {
            let one = dhayavar_model::EffectSet { use_: item.effects.use_.clone(), ..Default::default() };
            describe(&one, ds, Perspective::Item)
                .into_iter()
                .flat_map(|g| g.lines)
                .collect::<Vec<_>>()
                .join("; ")
        })
        .unwrap_or_default();
    ItemRow {
        id: item.id.clone(),
        name: item.name.clone(),
        icon: item.icon.clone(),
        category: item.category.clone(),
        category_name: category_name(ds, &item.category),
        damage: if dmin == 0 && dmax == 0 { "–".into() } else { format!("{dmin}-{dmax}") },
        damage_max: nz(dmax),
        attack_chance: nz(stats.attack_chance.into()),
        attack_cost: nz(stats.attack_cost.into()),
        critical_chance: nz(stats.critical_chance.into()),
        critical_multiplier: if stats.critical_multiplier == 0.0 { f64::NAN } else { f64::from(stats.critical_multiplier) },
        block_chance: nz(stats.block_chance.into()),
        max_hp: nz(stats.max_hp.into()),
        max_ap: nz(stats.max_ap.into()),
        damage_resistance: nz(stats.damage_resistance.into()),
        move_cost: nz(stats.move_cost.into()),
        use_cost: nz(stats.use_cost.into()),
        reequip_cost: nz(stats.reequip_cost.into()),
        price: nz(i64::from(cost)),
        buy: nz(i64::from(with_modifier(cost, BUY_MARKUP))),
        sell: nz(i64::from(with_modifier(cost, SELL_MODIFIER))),
        effect: used,
    }
}

fn category_name(ds: &Dataset, id: &str) -> String {
    category(ds, id).map_or_else(|| id.to_string(), |c| c.name.clone())
}

fn category<'a>(ds: &'a Dataset, id: &str) -> Option<&'a ItemCategory> {
    ds.categories.iter().find(|c| c.id == id)
}

/// The tab strip: the categories that have items, in the game's order, then
/// categories only the items name.
fn tabs_of(ds: &Dataset) -> Vec<(String, String)> {
    let used = |id: &str| ds.items.iter().any(|i| i.category == id);
    let mut tabs: Vec<(String, String)> = ds
        .categories
        .iter()
        .filter(|c| used(&c.id))
        .map(|c| (c.id.clone(), c.name.clone()))
        .collect();
    for item in &ds.items {
        if !tabs.iter().any(|(id, _)| *id == item.category) {
            tabs.push((item.category.clone(), item.category.clone()));
        }
    }
    tabs
}

/// The one-line header of a category tab.
fn category_note(c: &ItemCategory) -> String {
    format!(
        "{}: inventory slot {}, size {}, action {}",
        c.name,
        c.inventory_slot.as_deref().unwrap_or("none"),
        if c.size.is_empty() { "n/a" } else { &c.size },
        if c.action_type.is_empty() { "n/a" } else { &c.action_type },
    )
}

fn icon_col() -> Column<ItemRow> {
    Column::custom("icon", "", 40, |r: &ItemRow| view! { <Icon id=r.icon.clone() size=24/> }.into_any()).sticky()
}

fn stat_columns() -> Vec<Column<ItemRow>> {
    let num = |id, label, w, f: fn(&ItemRow) -> f64, g| Column::number(id, label, w, f).group(g);
    vec![
        icon_col(),
        Column::text("name", "Name", 190, |r: &ItemRow| r.name.clone()).sticky(),
        Column::text("category", "Category", 110, |r: &ItemRow| r.category_name.clone()),
        Column::text("damage", "Damage", 80, |r: &ItemRow| r.damage.clone())
            .group(COMBAT)
            .sort_by(|r| SortKey::Num(r.damage_max))
            .align_right(),
        num("attack_chance", "Atk %", 70, |r| r.attack_chance, COMBAT),
        num("attack_cost", "Atk AP", 70, |r| r.attack_cost, COMBAT),
        num("critical_chance", "Crit %", 70, |r| r.critical_chance, COMBAT),
        num("critical_multiplier", "Crit ×", 70, |r| r.critical_multiplier, COMBAT),
        num("block_chance", "Block %", 80, |r| r.block_chance, COMBAT),
        num("max_hp", "Max HP", 80, |r| r.max_hp, RESIST),
        num("max_ap", "Max AP", 80, |r| r.max_ap, RESIST),
        num("damage_resistance", "Resist", 80, |r| r.damage_resistance, RESIST),
        num("move_cost", "Move AP", 80, |r| r.move_cost, RESIST),
        num("use_cost", "Use AP", 80, |r| r.use_cost, RESIST),
        num("reequip_cost", "Re-equip AP", 100, |r| r.reequip_cost, RESIST),
        num("price", "Base price", 90, |r| r.price, ECONOMY),
        num("buy", "Buy", 80, |r| r.buy, ECONOMY),
        num("sell", "Sell", 80, |r| r.sell, ECONOMY),
    ]
}

/// The Potions tab: what the potion does and what it costs.
fn potion_columns() -> Vec<Column<ItemRow>> {
    vec![
        icon_col(),
        Column::text("name", "Name", 190, |r: &ItemRow| r.name.clone()).sticky(),
        Column::text("effect", "Effect", 420, |r: &ItemRow| r.effect.clone()),
        Column::number("price", "Base price", 90, |r: &ItemRow| r.price),
        Column::number("buy", "Buy", 80, |r: &ItemRow| r.buy),
        Column::number("sell", "Sell", 80, |r: &ItemRow| r.sell),
    ]
}

#[component]
pub fn ItemsPage() -> impl IntoView {
    view! {
        <article class="page-wide">
            <h1>"Items"</h1>
            {with_data(|ds| view! { <ItemsView ds=ds/> }.into_any())}
        </article>
    }
}

#[component]
fn ItemsView(ds: Rc<Dataset>) -> impl IntoView {
    let router = use_router();
    let all: Vec<ItemRow> = ds.items.iter().map(|i| row_of(i, &ds)).collect();
    let tabs = tabs_of(&ds);
    let tab = RwSignal::new(String::new());
    let potions = Memo::new(move |_| tab.get() == POTION);

    let shown = {
        Memo::new(move |_| {
            let t = tab.get();
            if t.is_empty() {
                all.clone()
            } else {
                all.iter().filter(|r| r.category == t).cloned().collect()
            }
        })
    };

    let current = use_detail_id();
    let selected = Signal::derive(move || {
        let id = current.get()?;
        shown.with(|rows| rows.iter().position(|r| r.id == id))
    });
    let on_row_click = Callback::new(move |i: usize| {
        if let Some(id) = shown.with(|rows| rows.get(i).map(|r| r.id.clone())) {
            if let Some(route) = Route::Items.detail(&id) {
                router.navigate(&route.path());
            }
        }
    });

    let notes: Vec<(String, String)> = ds.categories.iter().map(|c| (c.id.clone(), category_note(c))).collect();
    let note = move || {
        let t = tab.get();
        notes
            .iter()
            .find(|(id, _)| *id == t)
            .map(|(_, text)| view! { <p class="category-note" data-category-note>{text.clone()}</p> })
    };

    let tab_buttons = std::iter::once((String::new(), "All".to_string()))
        .chain(tabs)
        .map(|(id, name)| {
            let pressed = {
                let id = id.clone();
                move || (tab.get() == id).to_string()
            };
            let id2 = id.clone();
            view! {
                <button type="button" data-category=id aria-pressed=pressed on:click=move |_| tab.set(id2.clone())>
                    {name}
                </button>
            }
        })
        .collect_view();

    let table = move || {
        if potions.get() {
            view! {
                <DataTable rows=shown.into() columns=potion_columns() on_row_click selected label="Potions"/>
            }
            .into_any()
        } else {
            view! {
                <DataTable
                    rows=shown.into()
                    columns=stat_columns()
                    on_row_click
                    selected
                    label="Items"
                    initial_group="combat"
                />
            }
            .into_any()
        }
    };

    let known: Rc<dyn Fn(&str) -> bool> = {
        let ds = ds.clone();
        Rc::new(move |id| ds.items.iter().any(|i| i.id == id))
    };
    let detail: Rc<dyn Fn(String) -> AnyView> = {
        let ds = ds.clone();
        Rc::new(move |id| item_detail(&ds, &id))
    };

    view! {
        <DetailRoute list=Route::Items list_label="Items" known detail>
            <div class="category-tabs" data-category-tabs role="group" aria-label="Category">{tab_buttons}</div>
            {note}
            {table}
        </DetailRoute>
    }
}

fn item_detail(ds: &Dataset, id: &str) -> AnyView {
    let Some(item) = ds.items.iter().find(|i| i.id == id) else {
        return ().into_any();
    };
    let row = row_of(item, ds);
    let effects = effects_view(ds, describe(&item.effects, ds, Perspective::Item));

    let dropped = (!item.dropped_by.is_empty()).then(|| {
        let rows = item
            .dropped_by
            .iter()
            .map(|d| {
                view! {
                    <tr>
                        <td>{actor_link(ds, d.actor)}</td>
                        <td class="num">{percent(d.chance)}</td>
                        <td class="num">{qty_range(d.qty_min, d.qty_max)}</td>
                    </tr>
                }
            })
            .collect_view();
        view! {
            <section class="detail-section" data-dropped-by>
                <h2>"Dropped by"</h2>
                <table class="mini-table">
                    <thead><tr><th>"Monster"</th><th>"Chance"</th><th>"Qty"</th></tr></thead>
                    <tbody>{rows}</tbody>
                </table>
            </section>
        }
    });
    let sold = (!item.sold_by.is_empty()).then(|| {
        let links = item.sold_by.iter().map(|&a| view! { <li>{actor_link(ds, a)}</li> }).collect_view();
        view! { <section class="detail-section" data-sold-by><h2>"Sold by"</h2><ul>{links}</ul></section> }
    });
    let quests = (!item.given_by_quests.is_empty()).then(|| {
        let lines = item
            .given_by_quests
            .iter()
            .filter_map(|&(q, a)| {
                let quest = ds.quests.get(q.index()).filter(|q| q.show_in_log)?;
                Some(view! {
                    <li><a href=Route::Quest(quest.id.clone()).path()>{quest.name.clone()}</a>" (from " {actor_link(ds, a)} ")"</li>
                })
            })
            .collect_view();
        view! { <section class="detail-section" data-given-by><h2>"Given by quests"</h2><ul>{lines}</ul></section> }
    });

    let cat_line = category(ds, &item.category).map(category_note).unwrap_or_else(|| row.category_name.clone());
    view! {
        <div class="detail-head">
            <Icon id=item.icon.clone() size=48 label=item.name.clone()/>
            <h1>{item.name.clone()}</h1>
        </div>
        <p class="detail-sub">{cat_line}</p>
        {(!item.description.is_empty()).then(|| view! { <p>{item.description.clone()}</p> })}
        <dl class="facts">
            <dt>"Base price"</dt><dd>{money(row.price)}</dd>
            <dt>"Buy"</dt><dd>{money(row.buy)}</dd>
            <dt>"Sell"</dt><dd>{money(row.sell)}</dd>
        </dl>
        {effects}
        {dropped}
        {sold}
        {quests}
    }
    .into_any()
}

/// A price, or a dash for an item with none.
fn money(n: f64) -> String {
    if n.is_finite() { format!("{n:.0} gold") } else { "–".into() }
}
