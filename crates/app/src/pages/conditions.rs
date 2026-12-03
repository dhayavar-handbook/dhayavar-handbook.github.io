//! `/conditions` and `/conditions/<id>`: buffs, debuffs and damage over time,
//! each with one plain-language effect sentence, who applies it and what
//! cures it.

use super::common::{actor_link, nz, percent, with_data};
use crate::detail::{use_detail_id, DetailRoute};
use crate::icon::Icon;
use crate::router::use_router;
use crate::table::{Column, ColumnGroup, DataTable};
use dhayavar_game_logic::effects::describe_condition;
use dhayavar_game_logic::routes::Route;
use dhayavar_model::{Aim, AppliedBy, Applier, Condition, Dataset, Trigger};
use leptos::prelude::*;
use std::rc::Rc;

const EFFECT: ColumnGroup = ColumnGroup { id: "effect", label: "Effect" };
const STATS: ColumnGroup = ColumnGroup { id: "stats", label: "Raw stats" };

#[derive(Clone, PartialEq)]
struct CondRow {
    id: String,
    name: String,
    icon: Option<String>,
    category: String,
    positive: bool,
    stackable: bool,
    effect: String,
    stats: [f64; 13],
}

fn row_of(c: &Condition) -> CondRow {
    let s = &c.effect.stats;
    CondRow {
        id: c.id.clone(),
        name: c.name.clone(),
        icon: c.icon.clone(),
        category: c.category.clone(),
        positive: c.positive,
        stackable: c.stackable,
        effect: describe_condition(c).join("; "),
        stats: [
            nz(s.max_hp.into()),
            nz(s.max_ap.into()),
            nz(s.attack_chance.into()),
            nz(s.attack_cost.into()),
            nz(s.damage_min.into()),
            nz(s.damage_max.into()),
            nz(s.block_chance.into()),
            nz(s.damage_resistance.into()),
            nz(s.critical_chance.into()),
            if s.critical_multiplier == 0.0 { f64::NAN } else { f64::from(s.critical_multiplier) },
            nz(s.move_cost.into()),
            nz(s.use_cost.into()),
            nz(s.reequip_cost.into()),
        ],
    }
}

fn columns() -> Vec<Column<CondRow>> {
    let stat = |i: usize, id, label| Column::number(id, label, 80, move |r: &CondRow| r.stats[i]).group(STATS);
    vec![
        Column::custom("icon", "", 40, |r: &CondRow| view! { <Icon id=r.icon.clone() size=24/> }.into_any()).sticky(),
        Column::text("name", "Name", 170, |r: &CondRow| r.name.clone()).sticky(),
        Column::text("kind", "Kind", 80, |r: &CondRow| kind(r.positive).to_string()),
        Column::text("category", "Category", 100, |r: &CondRow| r.category.clone()),
        Column::text("stacks", "Stacks", 70, |r: &CondRow| if r.stackable { "yes".into() } else { "no".into() }),
        Column::text("effect", "Effect", 520, |r: &CondRow| r.effect.clone()).group(EFFECT),
        stat(0, "max_hp", "Max HP"),
        stat(1, "max_ap", "Max AP"),
        stat(2, "attack_chance", "Atk %"),
        stat(3, "attack_cost", "Atk AP"),
        stat(4, "damage_min", "Dmg min"),
        stat(5, "damage_max", "Dmg max"),
        stat(6, "block_chance", "Block %"),
        stat(7, "resist", "Resist"),
        stat(8, "crit_chance", "Crit %"),
        stat(9, "crit_mult", "Crit ×"),
        stat(10, "move_cost", "Move AP"),
        stat(11, "use_cost", "Use AP"),
        stat(12, "reequip_cost", "Re-equip AP"),
    ]
}

fn kind(positive: bool) -> &'static str {
    if positive { "buff" } else { "debuff" }
}

#[component]
pub fn ConditionsPage() -> impl IntoView {
    view! {
        <article class="page-wide">
            <h1>"Conditions"</h1>
            {with_data(|ds| view! { <ConditionsView ds=ds/> }.into_any())}
        </article>
    }
}

#[component]
fn ConditionsView(ds: Rc<Dataset>) -> impl IntoView {
    let router = use_router();
    let all: Vec<CondRow> = ds.conditions.iter().map(row_of).collect();
    let mut categories: Vec<String> = all.iter().map(|r| r.category.clone()).filter(|c| !c.is_empty()).collect();
    categories.sort();
    categories.dedup();

    let category = RwSignal::new(String::new());
    let kind_filter = RwSignal::new(String::new());
    let stacks = RwSignal::new(false);
    let shown = Memo::new(move |_| {
        let (cat, k) = (category.get(), kind_filter.get());
        all.iter()
            .filter(|r| cat.is_empty() || r.category == cat)
            .filter(|r| k.is_empty() || kind(r.positive) == k)
            .filter(|r| !stacks.get() || r.stackable)
            .cloned()
            .collect::<Vec<_>>()
    });
    let current = use_detail_id();
    let selected = Signal::derive(move || {
        let id = current.get()?;
        shown.with(|rows| rows.iter().position(|r| r.id == id))
    });
    let on_row_click = Callback::new(move |i: usize| {
        if let Some(id) = shown.with(|rows| rows.get(i).map(|r| r.id.clone())) {
            if let Some(route) = Route::Conditions.detail(&id) {
                router.navigate(&route.path());
            }
        }
    });
    let known: Rc<dyn Fn(&str) -> bool> = {
        let ds = ds.clone();
        Rc::new(move |id| ds.conditions.iter().any(|c| c.id == id))
    };
    let detail: Rc<dyn Fn(String) -> AnyView> = {
        let ds = ds.clone();
        Rc::new(move |id| condition_detail(&ds, &id))
    };
    let options = categories
        .into_iter()
        .map(|c| view! { <option value=c.clone()>{c.clone()}</option> })
        .collect_view();
    view! {
        <DetailRoute list=Route::Conditions list_label="Conditions" known detail>
            <div class="filters">
                <label>
                    "Kind "
                    <select data-filter-kind on:change=move |e| kind_filter.set(event_target_value(&e))>
                        <option value="">"Buffs and debuffs"</option>
                        <option value="buff">"Buffs"</option>
                        <option value="debuff">"Debuffs"</option>
                    </select>
                </label>
                <label>
                    "Category "
                    <select data-filter-category on:change=move |e| category.set(event_target_value(&e))>
                        <option value="">"All categories"</option>
                        {options}
                    </select>
                </label>
                <label>
                    <input type="checkbox" data-filter-stacks on:change=move |e| stacks.set(event_target_checked(&e))/>
                    " Stacks"
                </label>
            </div>
            <DataTable
                rows=shown.into()
                columns=columns()
                on_row_click
                selected
                label="Conditions"
                initial_group="effect"
            />
        </DetailRoute>
    }
}

fn trigger_label(t: Trigger) -> &'static str {
    match t {
        Trigger::Equip => "while equipped",
        Trigger::Use => "when used",
        Trigger::Hit => "when it hits",
        Trigger::HitReceived => "when it is hit",
        Trigger::Kill => "when it kills",
        Trigger::Death => "when it dies",
        Trigger::Dialogue => "in conversation",
    }
}

/// One "applied by" / "cured by" entry as a list item.
fn entry_view(ds: &Dataset, e: &AppliedBy, cure: bool) -> AnyView {
    let who = match &e.by {
        Applier::Item(i) => ds.items.get(i.index()).map(|item| {
            view! { <a href=Route::Item(item.id.clone()).path()>{item.name.clone()}</a> }.into_any()
        }),
        Applier::Actor(a) => Some(actor_link(ds, *a)),
        Applier::Dialogue { actor: Some(a), .. } => Some(actor_link(ds, *a)),
        Applier::Dialogue { actor: None, .. } => Some("a map script".into_any()),
    };
    let Some(who) = who else { return ().into_any() };
    let mut parts = vec![trigger_label(e.trigger).to_string()];
    if e.chance > 0.0 && e.chance < 100.0 {
        parts.push(format!("{} chance", percent(e.chance)));
    }
    if !cure && e.magnitude > 0 {
        parts.push(format!("x{}", e.magnitude));
    }
    if e.duration > 0 {
        parts.push(format!("for {} round{}", e.duration, if e.duration == 1 { "" } else { "s" }));
    }
    if e.is_immunity() {
        parts.push("grants immunity".to_string());
    }
    if e.aim == Aim::Target {
        parts.push("to the opponent".to_string());
    }
    view! { <li>{who} ", " {parts.join(", ")}</li> }.into_any()
}

/// Entries grouped by what applies them: monsters, items, conversations.
fn grouped(ds: &Dataset, entries: &[AppliedBy], cure: bool) -> AnyView {
    use dhayavar_model::ActorKind;
    let monster = |e: &&AppliedBy| matches!(&e.by, Applier::Actor(a) if ds.actors.get(a.index()).is_some_and(|x| x.kind() == ActorKind::Monster));
    let item = |e: &&AppliedBy| matches!(e.by, Applier::Item(_));
    let rest = |e: &&AppliedBy| !monster(e) && !item(e);
    let section = |title: &'static str, list: Vec<&AppliedBy>| {
        (!list.is_empty()).then(|| {
            let lines = list.into_iter().map(|e| entry_view(ds, e, cure)).collect_view();
            view! { <h3>{title}</h3><ul>{lines}</ul> }
        })
    };
    view! {
        {section("Monsters", entries.iter().filter(monster).collect())}
        {section("Items", entries.iter().filter(item).collect())}
        {section("Conversations and NPCs", entries.iter().filter(rest).collect())}
    }
    .into_any()
}

fn condition_detail(ds: &Dataset, id: &str) -> AnyView {
    let Some(c) = ds.conditions.iter().find(|c| c.id == id) else {
        return ().into_any();
    };
    let lines = describe_condition(c);
    let effect = (!lines.is_empty()).then(|| {
        let items = lines.into_iter().map(|l| view! { <li>{l}</li> }).collect_view();
        view! { <section class="detail-section" data-effect><h2>"Effect"</h2><ul>{items}</ul></section> }
    });
    let applied = (!c.applied_by.is_empty())
        .then(|| view! { <section class="detail-section" data-applied-by><h2>"Applied by"</h2>{grouped(ds, &c.applied_by, false)}</section> });
    let cured = (!c.cured_by.is_empty())
        .then(|| view! { <section class="detail-section" data-cured-by><h2>"Cured by"</h2>{grouped(ds, &c.cured_by, true)}</section> });
    view! {
        <div class="detail-head">
            <Icon id=c.icon.clone() size=48 label=c.name.clone()/>
            <h1>{c.name.clone()}</h1>
        </div>
        <p>
            <span class=if c.positive { "badge badge-good" } else { "badge badge-danger" }>{kind(c.positive)}</span>
            " "
            <span class="badge">{if c.stackable { "stacks" } else { "does not stack" }}</span>
            " "
            {(!c.category.is_empty()).then(|| view! { <span class="badge">{c.category.clone()}</span> })}
        </p>
        {(!c.description.is_empty()).then(|| view! { <p>{c.description.clone()}</p> })}
        {effect}
        {applied}
        {cured}
    }
    .into_any()
}
