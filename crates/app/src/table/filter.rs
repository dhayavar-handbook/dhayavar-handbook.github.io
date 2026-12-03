//! The table's text filter.

/// Lowercase search words of `query`, split on whitespace.
pub fn tokens(query: &str) -> Vec<String> {
    query.split_whitespace().map(str::to_lowercase).collect()
}

/// Positions of the haystacks (already lowercase) that contain every word of
/// `query`, in order. A blank query keeps everything.
pub fn filter_indices(haystacks: &[String], query: &str) -> Vec<usize> {
    let words = tokens(query);
    haystacks
        .iter()
        .enumerate()
        .filter(|(_, h)| words.iter().all(|w| h.contains(w.as_str())))
        .map(|(i, _)| i)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hay(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_lowercase()).collect()
    }

    #[test]
    fn blank_query_keeps_every_row() {
        let h = hay(&["a", "b", "c"]);
        assert_eq!(filter_indices(&h, ""), [0, 1, 2]);
        assert_eq!(filter_indices(&h, "   "), [0, 1, 2]);
    }

    #[test]
    fn matching_ignores_case_and_looks_inside_words() {
        let h = hay(&["Iron Sword", "Wooden Shield", "Swordfish"]);
        assert_eq!(filter_indices(&h, "SWORD"), [0, 2]);
        assert_eq!(filter_indices(&h, "oden"), [1]);
    }

    #[test]
    fn every_word_must_match_in_any_order() {
        let h = hay(&[
            "iron sword weapon",
            "iron shield armor",
            "steel sword weapon",
        ]);
        assert_eq!(filter_indices(&h, "sword iron"), [0]);
        assert_eq!(filter_indices(&h, "iron  weapon"), [0]);
    }

    #[test]
    fn nothing_matching_is_an_empty_list() {
        assert!(filter_indices(&hay(&["a", "b"]), "zzz").is_empty());
    }

    #[test]
    fn tokens_are_lowercase_and_split_on_any_whitespace() {
        assert_eq!(tokens("  Iron\tSWORD \n"), ["iron", "sword"]);
        assert!(tokens("").is_empty());
    }
}
