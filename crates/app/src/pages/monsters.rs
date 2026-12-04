//! `/monsters` and `/monsters/<id>`: a stat table with filters by type and by
//! the map a monster is found in; the monster in a drawer or on a full page.

use super::common::{effects_view, nz, percent, qty_range, with_data};
use crate::detail::{use_detail_id, DetailRoute};
use crate::icon::Icon;
use crate::router::use_router;
use crate::table::{Column, ColumnGroup, DataTable, SortKey};
use dhayavar_game_logic::effects::describe_actor;
use dhayavar_game_logic::exp::monster_exp;
use dhayavar_game_logic::routes::Route;
use dhayavar_model::{Actor, ActorKind, Dataset};
use leptos::prelude::*;
use std::rc::Rc;

const BASICS: ColumnGroup = ColumnGroup { id: "basics", label: "Basics" };
const COMBAT: ColumnGroup = ColumnGroup { id: "combat", label: "Combat" };

#[derive(Clone, PartialEq)]
struct MonsterRow {
    id: String,
    name: String,
    icon: Option<String>,
    class: String,
    faction: String,
    hp: f64,
    ap: f64,
    exp: f64,
    found_in: f64,
    damage: String,
    damage_max: f64,
    attack_chance: f64,
    attack_cost: f64,
    block_chance: f64,
    resistance: f64,
    critical_chance: f64,
    critical_multiplier: f64,
    move_cost: f64,
    /// Lowercase names and ids of the maps it is found in, for the map filter.
    maps: String,
}

fn row_of(a: &Actor, ds: &Dataset) -> MonsterRow {
    let maps: Vec<String> = a
        .locations
        .iter()
        .filter_map(|m| ds.maps.get(m.index()))
        .flat_map(|m| [m.name.to_lowercase(), m.id.to_lowercase()])
        .collect();
    MonsterRow {
        id: a.id.clone(),
        name: a.name.clone(),
        icon: a.icon.clone(),
        class: a.monster_class.clone(),
        faction: a.faction.clone(),
        hp: nz(a.max_hp.into()),
        ap: nz(a.max_ap.into()),
        exp: nz(monster_exp(a).into()),
        found_in: nz(a.locations.len() as i64),
        damage: format!("{}-{}", a.damage_min, a.damage_max),
        damage_max: f64::from(a.damage_max),
        attack_chance: nz(a.attack_chance.into()),
        attack_cost: nz(a.attack_cost.into()),
        block_chance: nz(a.block_chance.into()),
        resistance: nz(a.damage_resistance.into()),
        critical_chance: nz(a.critical_chance.into()),
        critical_multiplier: f64::from(a.critical_multiplier),
        move_cost: nz(a.move_cost.into()),
        maps: maps.join(" "),
    }
}

fn columns() -> Vec<Column<MonsterRow>> {
    let num = |id, label, w, f: fn(&MonsterRow) -> f64, g| Column::number(id, label, w, f).group(g);
    vec![
        Column::custom("icon", "", 40, |r: &MonsterRow| view! { <Icon id=r.icon.clone() size=24/> }.into_any()).sticky(),
        Column::text("name", "Name", 190, |r: &MonsterRow| r.name.clone()).sticky(),
        Column::text("class", "Type", 110, |r: &MonsterRow| r.class.clone()).group(BASICS),
        Column::text("faction", "Faction", 120, |r: &MonsterRow| r.faction.clone()).group(BASICS),
        num("hp", "HP", 70, |r| r.hp, BASICS),
        num("exp", "XP", 70, |r| r.exp, BASICS),
        num("found_in", "Maps", 70, |r| r.found_in, BASICS),
        Column::text("damage", "Damage", 80, |r: &MonsterRow| r.damage.clone())
            .group(COMBAT)
            .sort_by(|r| SortKey::Num(r.damage_max))
            .align_right(),
        num("ap", "AP", 60, |r| r.ap, COMBAT),
        num("attack_chance", "Atk %", 70, |r| r.attack_chance, COMBAT),
        num("attack_cost", "Atk AP", 70, |r| r.attack_cost, COMBAT),
        num("block_chance", "Block %", 80, |r| r.block_chance, COMBAT),
        num("resistance", "Resist", 70, |r| r.resistance, COMBAT),
        num("critical_chance", "Crit %", 70, |r| r.critical_chance, COMBAT),
        num("critical_multiplier", "Crit ×", 70, |r| r.critical_multiplier, COMBAT),
        num("move_cost", "Move AP", 80, |r| r.move_cost, COMBAT),
    ]
}

#[component]
pub fn MonstersPage() -> impl IntoView {
    view! {
        <article class="page-wide">
            <h1>"Monsters"</h1>
            {with_data(|ds| view! { <MonstersView ds=ds/> }.into_any())}
        </article>
    }
}

#[component]
fn MonstersView(ds: Rc<Dataset>) -> impl IntoView {
    let router = use_router();
    let all: Vec<MonsterRow> = ds
        .actors
        .iter()
        .filter(|a| a.kind() == ActorKind::Monster && !a.friendly)
        .map(|a| row_of(a, &ds))
        .collect();
    let mut classes: Vec<String> = all.iter().map(|r| r.class.clone()).filter(|c| !c.is_empty()).collect();
    classes.sort();
    classes.dedup();

    let class = RwSignal::new(String::new());
    let map = RwSignal::new(String::new());
    let shown = Memo::new(move |_| {
        let (class, map) = (class.get(), map.get().trim().to_lowercase());
        all.iter()
            .filter(|r| class.is_empty() || r.class == class)
            .filter(|r| map.is_empty() || r.maps.contains(&map))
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
            if let Some(route) = Route::Monsters.detail(&id) {
                router.navigate(&route.path());
            }
        }
    });

    let class_options = classes
        .into_iter()
        .map(|c| view! { <option value=c.clone()>{c.clone()}</option> })
        .collect_view();

    let known: Rc<dyn Fn(&str) -> bool> = {
        let ds = ds.clone();
        Rc::new(move |id| ds.actors.iter().any(|a| a.id == id && a.kind() == ActorKind::Monster))
    };
    let detail: Rc<dyn Fn(String) -> AnyView> = {
        let ds = ds.clone();
        Rc::new(move |id| monster_detail(&ds, &id))
    };

    view! {
        <DetailRoute list=Route::Monsters list_label="Monsters" known detail>
            <div class="filters">
                <label>
                    "Type "
                    <select
                        data-filter-type
                        prop:value=move || class.get()
                        on:change=move |event| class.set(event_target_value(&event))
                    >
                        <option value="">"All types"</option>
                        {class_options}
                    </select>
                </label>
                <label>
                    "Found in map "
                    <input
                        type="search"
                        data-filter-map
                        placeholder="map name"
                        autocomplete="off"
                        prop:value=move || map.get()
                        on:input=move |event| map.set(event_target_value(&event))
                    />
                </label>
            </div>
            <DataTable
                rows=shown.into()
                columns=columns()
                on_row_click
                selected
                label="Monsters"
                initial_group="basics"
            />
        </DetailRoute>
    }
}

fn monster_detail(ds: &Dataset, id: &str) -> AnyView {
    let Some(a) = ds.actors.iter().find(|a| a.id == id && a.kind() == ActorKind::Monster) else {
        return ().into_any();
    };
    let effects = effects_view(ds, describe_actor(&a.effects, ds));

    let drops = a.droplist.and_then(|d| ds.droplists.get(d.index())).filter(|d| !d.entries.is_empty()).map(|list| {
        let rows = list
            .entries
            .iter()
            .filter_map(|e| {
                let item = ds.items.get(e.item.index())?;
                Some(view! {
                    <tr>
                        <td><a href=Route::Item(item.id.clone()).path()>{item.name.clone()}</a></td>
                        <td class="num">{percent(e.chance)}</td>
                        <td class="num">{qty_range(e.qty_min, e.qty_max)}</td>
                    </tr>
                })
            })
            .collect_view();
        view! {
            <section class="detail-section" data-drops>
                <h2>"Drops"</h2>
                <table class="mini-table">
                    <thead><tr><th>"Item"</th><th>"Chance"</th><th>"Qty"</th></tr></thead>
                    <tbody>{rows}</tbody>
                </table>
            </section>
        }
    });

    let found = (!a.locations.is_empty()).then(|| {
        let links = a
            .locations
            .iter()
            .filter_map(|m| ds.maps.get(m.index()))
            .map(|m| view! { <li><a href=format!("{}?focus={}", Route::Map(m.id.clone()).path(), a.id)>{m.name.clone()}</a></li> })
            .collect_view();
        view! { <section class="detail-section" data-found-in><h2>"Found in"</h2><ul>{links}</ul></section> }
    });

    let row = row_of(a, ds);
    let fact = |label: &'static str, value: String| view! { <dt>{label}</dt><dd>{value}</dd> };
    let num = |n: f64| if n.is_finite() { format!("{n}") } else { "–".to_string() };
    view! {
        <div class="detail-head">
            <Icon id=a.icon.clone() size=48 label=a.name.clone()/>
            <h1>{a.name.clone()}</h1>
        </div>
        <p class="detail-sub">
            {[a.monster_class.as_str(), a.faction.as_str()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" · ")}
        </p>
        <dl class="facts">
            {fact("HP", num(row.hp))}
            {fact("AP", num(row.ap))}
            {fact("Damage", row.damage.clone())}
            {fact("Attack chance", num(row.attack_chance))}
            {fact("Attack cost", num(row.attack_cost))}
            {fact("Block chance", num(row.block_chance))}
            {fact("Damage resistance", num(row.resistance))}
            {fact("Critical", format!("{}% × {}", a.critical_chance, a.critical_multiplier))}
            {fact("Move cost", num(row.move_cost))}
            {fact("XP", num(row.exp))}
        </dl>
        {effects}
        {drops}
        {found}
    }
    .into_any()
}
