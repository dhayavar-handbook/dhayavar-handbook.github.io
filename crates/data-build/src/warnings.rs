//! Non-fatal findings collected while building the dataset.

use thiserror::Error;

/// A problem worth reporting that does not stop the build.
///
/// Later pipeline stages add variants, hence `non_exhaustive`.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum Warning {
    /// The same id was defined more than once for one kind of record
    /// (for example in two monster files). The loader keeps all copies; linking
    /// keeps the last one in load order and drops the others.
    ///
    /// `files` lists the file of every copy in load order (relative to `res`,
    /// for example `raw/monsterlist_brimhaven.json`), so callers can tell which
    /// copy came from where. A file repeats if it holds the id twice.
    #[error("duplicate {kind} id `{id}` in {}", files.join(", "))]
    DuplicateId { kind: &'static str, id: String, files: Vec<String> },

    /// `count` conversation phrase ids are defined more than once. The game
    /// data has many of these on purpose, so linking reports them as one
    /// warning instead of one [`Warning::DuplicateId`] each (the last copy wins).
    #[error("{count} duplicate phrase ids (last copy kept)")]
    DuplicatePhrases { count: usize },

    /// A record refers to an id that does not exist; the reference is skipped.
    #[error("{from_kind} `{from_id}` refers to missing {to_kind} `{to_id}`")]
    UnresolvedRef { from_kind: &'static str, from_id: String, to_kind: &'static str, to_id: String },

    /// A chance that is neither a percentage nor a ratio like `1/10`; the
    /// entry is kept with a chance of 0.
    #[error("{from_kind} `{from_id}` has unreadable chance `{chance}`")]
    InvalidChance { from_kind: &'static str, from_id: String, chance: String },

    /// A map file or the world map could not be read; `map` names it. A map
    /// that fails is left out of the dataset.
    #[error("cannot parse {map}: {message}")]
    MapParse { map: String, message: String },

    /// A world-map segment that `groups.toml` does not list; it is shown under
    /// "Other areas".
    #[error("segment `{id}` is not listed in groups.toml (shown under Other areas)")]
    UnlistedSegment { id: String },

    /// A map is placed in more than one segment; the first placement is kept.
    #[error("map `{map}` is placed in segments `{first}` and `{second}` (first kept)")]
    MapInSeveralSegments { map: String, first: String, second: String },

    /// A stage of a quest shown in the log has no recovered prerequisite: no
    /// earlier stage of the quest leads to it and no stage of another quest is
    /// required on the way. The quest's first stage is exempt. The stage is
    /// still in the graph.
    #[error("quest `{quest}` stage {progress} has no recovered prerequisite")]
    StageWithoutPrerequisite { quest: String, progress: u32 },

    /// A conversation reaches a fight (`F` reply) with `actor` speaking, but
    /// that actor has no combat stats, so there is no monster entry to link.
    #[error("actor `{actor}` fights at phrase `{phrase}` but has no combat stats")]
    HostileWithoutStats { actor: String, phrase: String },

    /// The backward walk from the phrase setting a stage stopped after
    /// `quests::MAX_CHAIN` phrases with ways still open: edges or needs
    /// further back may be missing.
    #[error("walk back from phrase `{phrase}` (quest `{quest}` stage {progress}) cut at the chain limit")]
    StageWalkCut { quest: String, progress: i64, phrase: String },

    /// An icon id (`sheet:index`) that cannot be cut from the game's sprite
    /// sheets (malformed id, missing or unreadable sheet, index past the end).
    /// The icon is left out of the atlas and of `Dataset::icons`.
    #[error("icon `{icon}` left out of the atlas: {reason}")]
    UnknownIcon { icon: String, reason: String },

    /// Part of a map could not be drawn (missing or unreadable tilesheet,
    /// tile id outside every tileset or past the end of its sheet). Those
    /// tiles are left transparent; the rest of the map is rendered.
    #[error("map `{map}`: {message}")]
    MapRender { map: String, message: String },

    /// A conversation effect that changes the map is not started by any
    /// script area or sign, so the Wayfinder has no teleport edge for it.
    #[error("teleport not reachable: {phrase}")]
    TeleportNotReachable { phrase: String },

    /// The first visit (core blob, icon atlas and WASM as transferred) is
    /// over the spec's budget.
    #[error(
        "first visit is {} bytes (core {core_gz} + atlas {atlas} + wasm {wasm_gz}, compressed), over the {budget} byte budget",
        core_gz + atlas + wasm_gz
    )]
    OverBudget { core_gz: u64, atlas: u64, wasm_gz: u64, budget: u64 },
}
