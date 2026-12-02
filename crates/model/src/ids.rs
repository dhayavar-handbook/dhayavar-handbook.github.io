//! Typed indices into the `Dataset` vectors, so they cannot be mixed up.

use serde::{Deserialize, Serialize};

macro_rules! idx_type {
    ($($(#[$m:meta])* $name:ident),* $(,)?) => {$(
        $(#[$m])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        pub struct $name(pub u32);

        impl $name {
            /// Position in the owning vector.
            pub fn index(self) -> usize {
                self.0 as usize
            }
        }
    )*};
}

idx_type!(
    /// Index into `Dataset::items`.
    ItemIdx,
    /// Index into `Dataset::actors`.
    ActorIdx,
    /// Index into `Dataset::conditions`.
    CondIdx,
    /// Index into `Dataset::quests`.
    QuestIdx,
    /// Index into `Dataset::maps`.
    MapIdx,
    /// Index into `Dataset::droplists`.
    DroplistIdx,
);

/// Name of an icon in the sprite sheets.
pub type IconId = String;

/// Kind of entity a search hit points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EntityKind {
    Item,
    Monster,
    Npc,
    Condition,
    Quest,
    Map,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_returns_the_wrapped_position() {
        assert_eq!(ItemIdx(7).index(), 7);
        assert_eq!(MapIdx(0).index(), 0);
    }
}
