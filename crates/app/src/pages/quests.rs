//! `/quests` and `/quests/<id>`: a list of quest names, and per quest a
//! full page with the stage graph drawn like a git log: a square node per
//! stage on a lane, forks and merges as curves. No stage numbers are shown.

use super::common::{actor_link, with_data};
use crate::data::use_text;
use crate::icon::Icon;
use crate::router::use_router;
use crate::table::{Column, DataTable, SortKey};
use dhayavar_game_logic::lanes::{collapsible, focus_set, layout, LaneRow};
use dhayavar_game_logic::routes::Route;
use dhayavar_model::{Dataset, Need, Quest, QuestIdx, StageNode};
use leptos::prelude::*;
use std::collections::BTreeSet;
use std::rc::Rc;
use wasm_bindgen::JsCast;

/// Rows kept visible at each end of a folded run.
const KEEP: usize = 2;
/// Width of one lane in the gutter, in px (matches `--lane-w` in the CSS).
const LANE_W: u32 = 22;

#[derive(Clone, PartialEq)]
struct QuestRow {
    id: String,
    name: String,
    icon: Option<String>,
    stages: f64,
    xp: f64,
    starts_with: String,
}

fn row_of(q: &Quest, ds: &Dataset) -> QuestRow {
    let starter = q.starts_with.and_then(|a| ds.actors.get(a.index()));
    QuestRow {
        id: q.id.clone(),
        name: q.name.clone(),
        icon: starter.and_then(|a| a.icon.clone()),
        stages: q.stages.len() as f64,
        xp: q.stages.iter().map(|s| f64::from(s.xp)).sum(),
        starts_with: starter.map(|a| a.name.clone()).unwrap_or_default(),
    }
}

fn columns() -> Vec<Column<QuestRow>> {
    vec![
        Column::custom("icon", "", 40, |r: &QuestRow| view! { <Icon id=r.icon.clone() size=24/> }.into_any()).sticky(),
        Column::text("name", "Name", 280, |r: &QuestRow| r.name.clone()).sticky(),
        Column::number("stages", "Stages", 80, |r: &QuestRow| r.stages),
        Column::number("xp", "Total XP", 90, |r: &QuestRow| r.xp).sort_by(|r| SortKey::Num(r.xp)),
        Column::text("starts_with", "Starts with", 200, |r: &QuestRow| r.starts_with.clone()),
    ]
}

/// The quests section: the list, or one quest when the URL names it. Quests
/// have no drawer, so the list is simply replaced.
#[component]
pub fn QuestsPage() -> impl IntoView {
    let router = use_router();
    let id = Memo::new(move |_| router.route().and_then(|r| r.id().map(str::to_string)));
    move || match id.get() {
        None => view! { <QuestList/> }.into_any(),
        Some(id) => view! { <QuestPage id/> }.into_any(),
    }
}

#[component]
fn QuestList() -> impl IntoView {
    view! {
        <article class="page-wide">
            <h1>"Quests"</h1>
            {with_data(|ds| view! { <QuestListBody ds=ds/> }.into_any())}
        </article>
    }
}

#[component]
fn QuestListBody(ds: Rc<Dataset>) -> impl IntoView {
    let router = use_router();
    let rows = Signal::stored(ds.quests.iter().filter(|q| q.show_in_log).map(|q| row_of(q, &ds)).collect::<Vec<_>>());
    let on_row_click = Callback::new(move |i: usize| {
        if let Some(id) = rows.with(|r| r.get(i).map(|r| r.id.clone())) {
            router.navigate(&Route::Quest(id).path());
        }
    });
    view! { <DataTable rows columns=columns() on_row_click label="Quests"/> }
}

#[component]
fn QuestPage(id: String) -> impl IntoView {
    view! {
        <article class="page-wide">
            {with_data(move |ds| match ds.quests.iter().position(|q| q.id == id) {
                Some(i) => view! { <QuestBody ds=ds.clone() idx=QuestIdx(i as u32)/> }.into_any(),
                None => view! {
                    <h1>"Not found"</h1>
                    <p>"There is no quest " <code>{id.clone()}</code> ". " <a href=Route::Quests.path()>"Back to Quests"</a></p>
                }
                .into_any(),
            })}
        </article>
    }
}

#[component]
fn QuestBody(ds: Rc<Dataset>, idx: QuestIdx) -> impl IntoView {
    let quest = ds.quests[idx.index()].clone();
    let text = use_text();
    let rows = layout(&quest.graph);
    let folds = collapsible(&rows, KEEP);
    let lanes = rows
        .iter()
        .flat_map(|r| std::iter::once(r.lane).chain(r.pass.iter().copied()).chain(r.fork_to.iter().copied()).chain(r.merge_from.iter().copied()))
        .max()
        .map_or(1, |m| u32::from(m) + 1);
    let opened = RwSignal::new(BTreeSet::<usize>::new());
    // The branch the page is focused on, if any.
    let focus = RwSignal::new(None::<u32>);
    let ds = StoredValue::new_local(ds);
    let rows = StoredValue::new(rows);
    // The branches that are lit while one is focused: it, its forked children, what merged into it.
    let lit = Memo::new(move |_| focus.get().map(|b| rows.with_value(|r| focus_set(r, b))));
    let graph = quest.graph.clone();

    let body = move || {
        let mut out = Vec::new();
        let mut i = 0;
        let rows = rows.get_value();
        while i < rows.len() {
            if let Some(fold) = folds.iter().find(|f| f.start == i) {
                if !opened.with(|o| o.contains(&i)) {
                    let hidden = fold.len();
                    let start = i;
                    out.push(
                        view! {
                            <div class="stage-fold">
                                <button type="button" class="btn-link" data-fold on:click=move |_| opened.update(|o| { o.insert(start); })>
                                    {format!("{hidden} more stages")}
                                </button>
                            </div>
                        }
                        .into_any(),
                    );
                    i = fold.end;
                    continue;
                }
            }
            let row = rows[i].clone();
            let node = graph.nodes[row.node as usize].clone();
            out.push(stage_view(ds, text, idx, row, node, lanes, focus, lit));
            i += 1;
        }
        out
    };

    view! {
        <p class="detail-bar"><a class="btn-link" href=Route::Quests.path()>"← Back to Quests"</a></p>
        <h1>{quest.name.clone()}</h1>
        <p class="branch-bar" data-branch-bar hidden=move || focus.get().is_none()>
            "Showing one branch. "
            <button type="button" class="btn-link" data-branch-clear on:click=move |_| focus.set(None)>"Show all stages"</button>
        </p>
        <div class="quest-graph" data-quest-graph class:is-focused=move || focus.get().is_some() style=format!("--lane-w:{LANE_W}px")>{body}</div>
    }
}

/// One stage: the gutter with its connectors, and the card. Clicking a
/// connector, the node or the card focuses the stage's branch: the other
/// stages shrink and fade, the branch stays as it is.
fn stage_view(
    ds: StoredValue<Rc<Dataset>, LocalStorage>,
    text: crate::data::TextResource,
    quest: QuestIdx,
    row: LaneRow,
    node: StageNode,
    lanes: u32,
    focus: RwSignal<Option<u32>>,
    lit: Memo<Option<BTreeSet<u32>>>,
) -> AnyView {
    let x = |lane: u8| u32::from(lane) * LANE_W + LANE_W / 2;
    let me = x(row.lane);
    let mut shapes = Vec::new();
    let dimmed = move |branch: u32| lit.with(|l| l.as_ref().is_some_and(|l| !l.contains(&branch)));
    let toggle = move |branch: u32| focus.update(|f| *f = if *f == Some(branch) { None } else { Some(branch) });
    // A drawn line plus a wide invisible copy that takes the clicks.
    let line = move |x1: u32, y1: u32, x2: u32, y2: u32, lane: u8, branch: u32| {
        view! {
            <g class="conn" data-branch=branch class:dim=move || dimmed(branch)>
                <line class=format!("lane-{}", lane % 4) x1=x1 y1=y1 x2=x2 y2=y2/>
                <line class="hit" x1=x1 y1=y1 x2=x2 y2=y2 on:click=move |_| toggle(branch)/>
            </g>
        }
        .into_any()
    };
    let curve = move |from: (u32, u32), to: (u32, u32), lane: u8, branch: u32| {
        let d = format!("M{} {} C{} {},{} {},{} {}", from.0, from.1, from.0, (from.1 + to.1) / 2, to.0, (from.1 + to.1) / 2, to.0, to.1);
        view! {
            <g class="conn" data-branch=branch class:dim=move || dimmed(branch)>
                <path class=format!("lane-{}", lane % 4) d=d.clone() fill="none"/>
                <path class="hit" d=d fill="none" on:click=move |_| toggle(branch)/>
            </g>
        }
        .into_any()
    };
    let b = &row.branch;
    if row.top {
        shapes.push(line(me, 0, me, 50, row.lane, b.node));
    }
    if row.bottom {
        shapes.push(line(me, 50, me, 100, row.lane, b.node));
    }
    for (&l, &br) in row.pass.iter().zip(&b.pass) {
        shapes.push(line(x(l), 0, x(l), 100, l, br));
    }
    for (&l, &br) in row.fork_to.iter().zip(&b.fork_to) {
        shapes.push(curve((me, 50), (x(l), 100), l, br));
    }
    for (&l, &br) in row.merge_from.iter().zip(&b.merge_from) {
        shapes.push(curve((x(l), 0), (me, 50), l, br));
    }
    let width = lanes * LANE_W;
    let node_left = u32::from(row.lane) * LANE_W + LANE_W / 2 - 7;
    let branch = b.node;

    let story = move || match text.get() {
        None => "…".to_string(),
        Some(Ok(t)) => t.stage_text(quest, row.node as usize).to_string(),
        Some(Err(_)) => String::new(),
    };
    let set_by = ds.with_value(|ds| {
        node.set_by
            .iter()
            .filter_map(|s| s.actor)
            .map(|a| view! { <li>{actor_link(ds, a)}</li> })
            .collect_view()
    });
    let has_set_by = node.set_by.iter().any(|s| s.actor.is_some());
    let needs = ds.with_value(|ds| node.needs.iter().filter_map(|n| need_line(ds, n)).collect::<Vec<_>>());
    let end = node.finishes;
    // A click on the card focuses its branch, unless it landed on a link or button.
    let on_card = move |ev: web_sys::MouseEvent| {
        let on_control = ev
            .target()
            .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
            .is_some_and(|e| e.closest("a, button").ok().flatten().is_some());
        if !on_control {
            toggle(branch);
        }
    };
    view! {
        <div class="stage-row" data-stage data-end=end.to_string() data-branch=branch class:dim=move || dimmed(branch)>
            <div class="stage-gutter" style=format!("width:{width}px")>
                <svg viewBox=format!("0 0 {width} 100") preserveAspectRatio="none" aria-hidden="true">{shapes}</svg>
                <button type="button" class=format!("stage-node lane-{}", row.lane % 4) class:is-end=end style=format!("left:{node_left}px")
                    aria-label="Focus this branch" aria-pressed=move || (focus.get() == Some(branch)).to_string()
                    on:click=move |_| toggle(branch)></button>
            </div>
            <div class=format!("stage-card lane-{}", row.lane % 4) on:click=on_card>
                {end.then(|| view! { <span class="badge badge-end">"END"</span> })}
                <p class="stage-text">{story}</p>
                <div class="stage-more">
                    {has_set_by.then(|| view! { <p class="stage-meta">"Set by"</p><ul class="stage-list">{set_by}</ul> })}
                    {(!needs.is_empty()).then(|| view! {
                        <p class="stage-meta">"Needs"</p>
                        <ul class="stage-list">{needs.into_iter().map(|n| view! { <li>{n}</li> }).collect_view()}</ul>
                    })}
                    {(node.xp > 0).then(|| view! { <p class="stage-xp">{format!("XP {}", node.xp)}</p> })}
                </div>
            </div>
        </div>
    }
    .into_any()
}

/// What a stage needs, in words. Never shows progress numbers.
fn need_line(ds: &Dataset, need: &Need) -> Option<AnyView> {
    Some(match need {
        Need::Item { item, qty } => {
            let item = ds.items.get(item.index())?;
            let qty = if *qty > 1 { format!(" x{qty}") } else { String::new() };
            view! { <a href=Route::Item(item.id.clone()).path()>{item.name.clone()}</a> {qty} }.into_any()
        }
        Need::Quest { quest, .. } => {
            let q = ds.quests.get(quest.index())?;
            view! { "Progress in " <a href=Route::Quest(q.id.clone()).path()>{q.name.clone()}</a> }.into_any()
        }
        Need::Gold(n) => format!("{n} gold").into_any(),
        Need::Skill { skill, level } => format!("Skill {skill} {level}").into_any(),
        Need::Other(s) => s.clone().into_any(),
        Need::Kill { monster, count } => {
            let a = ds.actors.get(monster.index())?;
            view! { "Kill " {*count} "× " <a href=Route::Monster(a.id.clone()).path()>{a.name.clone()}</a> }.into_any()
        }
    })
}
