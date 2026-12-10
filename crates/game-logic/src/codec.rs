//! The calculator's share link: a build, its opponent and the optimizer
//! settings, as base64 of UTF-8 JSON in the `?b=` query parameter.
//!
//! The byte format is the old site's (`buildCodec.js`: `btoa(unescape(
//! encodeURIComponent(JSON.stringify(...))))`), so links made on the old site
//! open here and links made here would open there. Decoding is as forgiving
//! as the old code (a wrong-typed field falls back to its default), but ids
//! the game no longer has are reported in [`DecodeResult::dropped`] instead of
//! vanishing.
//!
//! Not done here: the level-dependent resets of the old decoder (level-up
//! choices, skill points and fortitude levels that no longer fit the level).
//! They belong to the calculator's state logic, which owns the level.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use base64::engine::general_purpose::{GeneralPurpose, GeneralPurposeConfig, STANDARD};
use base64::engine::DecodePaddingMode;
use base64::Engine;
use dhayavar_model::actors::ActorKind;
use dhayavar_model::Dataset;
use serde::Serialize;
use serde_json::Value;

use crate::combat::skill_data::skill_ids;

/// The nine equipment slots, in the engine's order.
pub const SLOTS: [&str; 9] = ["weapon", "shield", "head", "body", "hand", "feet", "neck", "leftring", "rightring"];
/// Slots the optimizer can switch off.
const DISABLEABLE: [&str; 2] = ["weapon", "shield"];
/// Old default of `DEFAULT_CANDIDATES_PER_SLOT`.
pub const DEFAULT_CANDIDATES_PER_SLOT: u32 = 6;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LevelUpChoices {
    pub health: u32,
    pub attack_chance: u32,
    pub attack_damage: u32,
    pub block_chance: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveCondition {
    pub condition_id: String,
    pub magnitude: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildSpec {
    pub level: u32,
    pub level_up_choices: LevelUpChoices,
    /// Skill id to level; only levels above 0.
    pub skill_levels: BTreeMap<String, u32>,
    /// Level at which each fortitude point was taken.
    pub fortitude_levels: Vec<u32>,
    /// Ids of the [`SkillGrant`](dhayavar_model::SkillGrant)s the user says they
    /// went through: each is one skill level that cost no skill point. Nothing
    /// else makes a level free (except the first level of a proficiency, see
    /// `build_rules`). Absent from links made by the old site.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub quest_skills: BTreeSet<String>,
    /// Slot (one of [`SLOTS`]) to item id; empty slots are absent.
    pub equipment: BTreeMap<String, String>,
    pub active_conditions: Vec<ActiveCondition>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HordeConfig {
    pub enabled: bool,
    /// At least 2.
    pub size: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OptimizerTarget {
    pub opponent_id: String,
    pub horde_config: HordeConfig,
}

/// The optimizer's settings. The three text fields stay text, as typed in
/// the form (an empty string means "no limit").
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OptimizerConfig {
    /// Slot to the item the optimizer must keep there.
    pub locks: BTreeMap<String, String>,
    pub disabled_slots: BTreeMap<String, bool>,
    pub max_item_level: String,
    pub candidates_per_slot: String,
    pub unlimited_candidates: bool,
    /// Slot to the item categories the optimizer may use there.
    pub category_filters: BTreeMap<String, Vec<String>>,
    pub excluded_item_ids: Vec<String>,
    pub limited_item_ids: Vec<String>,
    pub max_hp_loss_per_kill: String,
    pub optimizer_targets: Vec<OptimizerTarget>,
}

/// Everything a share link holds. Field order is the old encoder's.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Payload {
    pub build: BuildSpec,
    pub opponent_id: Option<String>,
    pub optimizer_config: OptimizerConfig,
    pub horde_config: HordeConfig,
}

impl Default for HordeConfig {
    fn default() -> Self {
        HordeConfig { enabled: false, size: 2 }
    }
}

impl Default for BuildSpec {
    fn default() -> Self {
        BuildSpec {
            level: 1,
            level_up_choices: LevelUpChoices { health: 0, attack_chance: 0, attack_damage: 0, block_chance: 0 },
            skill_levels: BTreeMap::new(),
            fortitude_levels: Vec::new(),
            quest_skills: BTreeSet::new(),
            equipment: BTreeMap::new(),
            active_conditions: Vec::new(),
        }
    }
}

impl Default for OptimizerConfig {
    fn default() -> Self {
        OptimizerConfig {
            locks: BTreeMap::new(),
            disabled_slots: DISABLEABLE.iter().map(|s| (s.to_string(), false)).collect(),
            max_item_level: String::new(),
            candidates_per_slot: DEFAULT_CANDIDATES_PER_SLOT.to_string(),
            unlimited_candidates: false,
            category_filters: BTreeMap::new(),
            excluded_item_ids: Vec::new(),
            limited_item_ids: Vec::new(),
            max_hp_loss_per_kill: String::new(),
            optimizer_targets: Vec::new(),
        }
    }
}

#[allow(clippy::derivable_impls)]
impl Default for Payload {
    fn default() -> Self {
        Payload {
            build: BuildSpec::default(),
            opponent_id: None,
            optimizer_config: OptimizerConfig::default(),
            horde_config: HordeConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefKind {
    Item,
    Monster,
    Condition,
    Skill,
    /// A claimed quest skill level (a [`SkillGrant`](dhayavar_model::SkillGrant) id).
    SkillGrant,
}

/// An id in the link that the current game data does not have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DroppedRef {
    pub kind: RefKind,
    pub id: String,
    /// Where it was used, for the notice (`equipment: head`, `optimizer: excluded items`).
    pub place: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DecodeResult {
    pub payload: Payload,
    pub dropped: Vec<DroppedRef>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodecError {
    /// No build in the input: blank, a link without `b`, or JSON without a build.
    Empty,
    NotBase64,
    NotJson,
}

impl std::fmt::Display for CodecError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            CodecError::Empty => "There is no build in that text.",
            CodecError::NotBase64 => "That is not a build link or code.",
            CodecError::NotJson => "That code does not hold a build.",
        })
    }
}

impl std::error::Error for CodecError {}

/// The ids a link may refer to.
#[derive(Default)]
pub struct KnownIds {
    pub items: HashSet<String>,
    pub monsters: HashSet<String>,
    pub conditions: HashSet<String>,
    pub skill_grants: HashSet<String>,
}

impl KnownIds {
    pub fn from_dataset(ds: &Dataset) -> KnownIds {
        KnownIds {
            items: ds.items.iter().map(|i| i.id.clone()).collect(),
            monsters: ds.actors.iter().filter(|a| a.kind() == ActorKind::Monster).map(|a| a.id.clone()).collect(),
            conditions: ds.conditions.iter().map(|c| c.id.clone()).collect(),
            skill_grants: ds.skill_grants.iter().map(|g| g.id.clone()).collect(),
        }
    }
}

/// The share code: base64 (standard alphabet, padded) of the payload's JSON.
pub fn encode_build(payload: &Payload) -> String {
    let json = serde_json::to_string(payload).expect("a payload always serializes");
    STANDARD.encode(json.as_bytes())
}

/// `?b=<code>` for a page URL; `+`, `/` and `=` are percent-encoded so no
/// reader turns the `+` into a space.
pub fn encode_query(payload: &Payload) -> String {
    let code = encode_build(payload);
    let mut out = String::from("?b=");
    for c in code.chars() {
        match c {
            '+' => out.push_str("%2B"),
            '/' => out.push_str("%2F"),
            '=' => out.push_str("%3D"),
            c => out.push(c),
        }
    }
    out
}

/// Reads a share link or code. Accepts the bare code, `?b=<code>`, or a whole
/// URL containing `b=<code>` (percent-encoded or not).
pub fn decode_build(input: &str, ds: &Dataset) -> Result<DecodeResult, CodecError> {
    decode_with(input, &KnownIds::from_dataset(ds))
}

pub fn decode_with(input: &str, known: &KnownIds) -> Result<DecodeResult, CodecError> {
    let code = extract_code(input).ok_or(CodecError::Empty)?;
    let bytes = lenient_base64().decode(code.as_bytes()).map_err(|_| CodecError::NotBase64)?;
    let value: Value = serde_json::from_slice(&bytes).map_err(|_| CodecError::NotJson)?;
    let obj = value.as_object().ok_or(CodecError::NotJson)?;
    let src = obj.get("build").and_then(Value::as_object).ok_or(CodecError::Empty)?;

    let mut dropped = Vec::new();
    let build = read_build(src, known, &mut dropped);
    let opponent_id = read_known(obj.get("opponentId"), &known.monsters, RefKind::Monster, "opponent", &mut dropped);
    let optimizer_config = match obj.get("optimizerConfig").and_then(Value::as_object) {
        Some(o) => read_optimizer(o, known, &mut dropped),
        None => OptimizerConfig::default(),
    };
    let horde_config = read_horde(obj.get("hordeConfig"));
    Ok(DecodeResult { payload: Payload { build, opponent_id, optimizer_config, horde_config }, dropped })
}

fn lenient_base64() -> GeneralPurpose {
    // Accept the URL-safe alphabet's `-`/`_` too, and missing padding.
    GeneralPurpose::new(
        &base64::alphabet::STANDARD,
        GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent),
    )
}

/// The code inside `input`, percent-decoded, with the URL-safe characters
/// mapped to the standard ones; `None` if there is no code.
fn extract_code(input: &str) -> Option<String> {
    let input = input.trim();
    let raw = if let Some(q) = input.find('?') {
        let query = &input[q + 1..];
        let query = query.split('#').next().unwrap_or("");
        query.split('&').find_map(|kv| kv.strip_prefix("b="))?
    } else if input.contains("://") {
        return None; // a link with no query: no build in it
    } else if let Some(rest) = input.strip_prefix("b=") {
        rest.split('#').next().unwrap_or("")
    } else {
        input
    };
    let decoded = percent_decode(raw);
    let code: String = decoded
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            '-' => '+',
            '_' => '/',
            c => c,
        })
        .collect();
    if code.is_empty() {
        None
    } else {
        Some(code)
    }
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) {
                out.push(h * 16 + l);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex(c: u8) -> Option<u8> {
    (c as char).to_digit(16).map(|d| d as u8)
}

// ---- field readers (the old decoder's per-field fallbacks) ----

fn whole(v: Option<&Value>) -> Option<u32> {
    let n = v?.as_f64()?;
    (n >= 0.0 && n.fract() == 0.0 && n <= u32::MAX as f64).then_some(n as u32)
}

fn text(v: Option<&Value>) -> Option<String> {
    v?.as_str().map(str::to_string)
}

fn read_known(
    v: Option<&Value>,
    known: &HashSet<String>,
    kind: RefKind,
    place: &str,
    dropped: &mut Vec<DroppedRef>,
) -> Option<String> {
    let id = text(v).filter(|s| !s.is_empty())?;
    if known.contains(&id) {
        Some(id)
    } else {
        dropped.push(DroppedRef { kind, id, place: place.to_string() });
        None
    }
}

/// An array of ids, keeping the known ones.
fn read_known_list(
    v: Option<&Value>,
    known: &HashSet<String>,
    kind: RefKind,
    place: &str,
    dropped: &mut Vec<DroppedRef>,
) -> Vec<String> {
    let mut out = Vec::new();
    for id in v.and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
        if known.contains(id) {
            out.push(id.to_string());
        } else {
            dropped.push(DroppedRef { kind, id: id.to_string(), place: place.to_string() });
        }
    }
    out
}

/// A slot-to-item object, keeping known slots with known items.
fn read_slot_items(
    v: Option<&Value>,
    known: &KnownIds,
    place: &str,
    dropped: &mut Vec<DroppedRef>,
) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let Some(obj) = v.and_then(Value::as_object) else { return out };
    for slot in SLOTS {
        let p = format!("{place}: {slot}");
        if let Some(id) = read_known(obj.get(slot), &known.items, RefKind::Item, &p, dropped) {
            out.insert(slot.to_string(), id);
        }
    }
    out
}

fn read_build(src: &serde_json::Map<String, Value>, known: &KnownIds, dropped: &mut Vec<DroppedRef>) -> BuildSpec {
    let mut b = BuildSpec::default();
    if let Some(n) = src.get("level").and_then(Value::as_f64) {
        if n >= 1.0 && n.fract() == 0.0 && n <= u32::MAX as f64 {
            b.level = n as u32;
        }
    }
    if let Some(c) = src.get("levelUpChoices").and_then(Value::as_object) {
        b.level_up_choices = LevelUpChoices {
            health: whole(c.get("health")).unwrap_or(0),
            attack_chance: whole(c.get("attackChance")).unwrap_or(0),
            attack_damage: whole(c.get("attackDamage")).unwrap_or(0),
            block_chance: whole(c.get("blockChance")).unwrap_or(0),
        };
    }
    if let Some(skills) = src.get("skillLevels").and_then(Value::as_object) {
        for (id, lvl) in skills {
            let Some(n) = whole(Some(lvl)).filter(|n| *n > 0) else { continue };
            if skill_ids::ALL.contains(&id.as_str()) {
                b.skill_levels.insert(id.clone(), n);
            } else {
                dropped.push(DroppedRef { kind: RefKind::Skill, id: id.clone(), place: "skills".into() });
            }
        }
    }
    if let Some(list) = src.get("fortitudeLevels").and_then(Value::as_array) {
        b.fortitude_levels = list.iter().filter_map(|v| whole(Some(v))).filter(|n| *n >= 1).collect();
    }
    b.quest_skills = read_known_list(src.get("questSkills"), &known.skill_grants, RefKind::SkillGrant, "quest skill levels", dropped)
        .into_iter()
        .collect();
    b.equipment = read_slot_items(src.get("equipment"), known, "equipment", dropped);
    if let Some(rows) = src.get("activeConditions").and_then(Value::as_array) {
        for row in rows.iter().filter_map(Value::as_object) {
            let Some(id) = text(row.get("conditionId")) else { continue };
            let Some(magnitude) = row.get("magnitude").and_then(Value::as_f64) else { continue };
            if known.conditions.contains(&id) {
                b.active_conditions.push(ActiveCondition { condition_id: id, magnitude });
            } else {
                dropped.push(DroppedRef { kind: RefKind::Condition, id, place: "conditions".into() });
            }
        }
    }
    b
}

fn read_horde(v: Option<&Value>) -> HordeConfig {
    let mut h = HordeConfig::default();
    if let Some(o) = v.and_then(Value::as_object) {
        if let Some(e) = o.get("enabled").and_then(Value::as_bool) {
            h.enabled = e;
        }
        if let Some(n) = whole(o.get("size")).filter(|n| *n >= 2) {
            h.size = n;
        }
    }
    h
}

#[allow(clippy::field_reassign_with_default)]
fn read_optimizer(src: &serde_json::Map<String, Value>, known: &KnownIds, dropped: &mut Vec<DroppedRef>) -> OptimizerConfig {
    let mut c = OptimizerConfig::default();
    c.locks = read_slot_items(src.get("locks"), known, "optimizer: locked items", dropped);
    if let Some(d) = src.get("disabledSlots").and_then(Value::as_object) {
        for slot in DISABLEABLE {
            if let Some(b) = d.get(slot).and_then(Value::as_bool) {
                c.disabled_slots.insert(slot.to_string(), b);
            }
        }
    }
    if let Some(s) = text(src.get("maxItemLevel")) {
        c.max_item_level = s;
    }
    if let Some(s) = text(src.get("candidatesPerSlot")) {
        c.candidates_per_slot = s;
    }
    if let Some(b) = src.get("unlimitedCandidates").and_then(Value::as_bool) {
        c.unlimited_candidates = b;
    }
    if let Some(f) = src.get("categoryFilters").and_then(Value::as_object) {
        for slot in SLOTS {
            if let Some(list) = f.get(slot).and_then(Value::as_array) {
                let ids = list.iter().filter_map(Value::as_str).map(str::to_string).collect();
                c.category_filters.insert(slot.to_string(), ids);
            }
        }
    }
    c.excluded_item_ids =
        read_known_list(src.get("excludedItemIds"), &known.items, RefKind::Item, "optimizer: excluded items", dropped);
    c.limited_item_ids =
        read_known_list(src.get("limitedItemIds"), &known.items, RefKind::Item, "optimizer: limited items", dropped);
    if let Some(s) = text(src.get("maxHpLossPerKill")) {
        c.max_hp_loss_per_kill = s;
    }
    if let Some(list) = src.get("optimizerTargets").and_then(Value::as_array) {
        for t in list.iter().filter_map(Value::as_object) {
            let Some(id) = read_known(t.get("opponentId"), &known.monsters, RefKind::Monster, "optimizer: targets", dropped)
            else {
                continue;
            };
            c.optimizer_targets.push(OptimizerTarget { opponent_id: id, horde_config: read_horde(t.get("hordeConfig")) });
        }
    }
    c
}
