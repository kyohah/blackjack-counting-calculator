// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 kyohah

use blackjack_evaluator::{Card, Deck, HandState};
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct DealPattern {
    pub dealer_card: Card,
    pub player_pattern: Deck,
    pub player_hand: HandState,
    pub all_deck: Deck,
    pub weight: usize,
}

/// Number of `dealer_card` buckets in default mode (`Card::iter()` =
/// V2..Ace = 10).
pub const DEALER_BUCKETS: usize = 10;

/// Number of `dealer_card` buckets in strict mode (`Card::iter_fine()` =
/// per-`TenRank` = 13).
pub const DEALER_BUCKETS_STRICT: usize = 13;

// ── Default mode: 10-rank patterns (550 = 55 × 10) ────────────────────────

/// All patterns (550). Sorted by `dealer_card.index()` immediately after
/// `generate_with`, so patterns with the same dealer card occupy a
/// contiguous region.
static DEAL_PATTERN_REPO: LazyLock<Vec<DealPattern>> = LazyLock::new(|| {
    let mut v = DealPattern::generate_with(false);
    v.sort_by_key(|p| p.dealer_card.index());
    v
});

/// `(start, end)` offsets per dealer bucket inside `DEAL_PATTERN_REPO`.
/// Indexed by `Card::index()` (0..10). Read via `for_dealer_at(d)`.
static DEAL_PATTERN_DEALER_RANGES: LazyLock<[(usize, usize); DEALER_BUCKETS]> =
    LazyLock::new(|| build_dealer_ranges(DealPattern::all(), |p| p.dealer_card.index()));

// ── Strict mode: 13-rank patterns (1183 = 91 × 13) ────────────────────────

/// All strict patterns (1183). Sorted by `fine_index()`.
static DEAL_PATTERN_REPO_STRICT: LazyLock<Vec<DealPattern>> = LazyLock::new(|| {
    let mut v = DealPattern::generate_with(true);
    v.sort_by_key(|p| p.dealer_card.fine_index());
    v
});

/// `(start, end)` offsets per dealer bucket in strict mode. Indexed by
/// `Card::fine_index()` (0..13).
static DEAL_PATTERN_DEALER_RANGES_STRICT: LazyLock<[(usize, usize); DEALER_BUCKETS_STRICT]> =
    LazyLock::new(|| build_dealer_ranges(DealPattern::all_strict(), |p| p.dealer_card.fine_index()));

/// Build a `[(start, end); N]` range table from `repo` (sorted by dealer
/// index).
///
/// `key` extracts the dealer index (`Card::index` / `Card::fine_index`);
/// `N` is the bucket count (10 or 13).
fn build_dealer_ranges<const N: usize>(
    repo: &[DealPattern],
    key: impl Fn(&DealPattern) -> usize,
) -> [(usize, usize); N] {
    let mut ranges = [(0usize, 0usize); N];
    let mut i = 0;
    for (bucket, range) in ranges.iter_mut().enumerate() {
        let start = i;
        while i < repo.len() && key(&repo[i]) == bucket {
            i += 1;
        }
        *range = (start, i);
    }
    debug_assert_eq!(i, repo.len(), "all patterns must belong to a bucket 0..{N}");
    ranges
}

impl DealPattern {
    fn new(
        dealer_card: Card,
        player_pattern: Deck,
        player_hand: HandState,
        all_deck: Deck,
        weight: usize,
    ) -> Self {
        DealPattern {
            dealer_card,
            player_pattern,
            player_hand,
            all_deck,
            weight,
        }
    }

    fn generate_player_patterns(strict: bool) -> Vec<Deck> {
        if strict {
            Card::iter_fine()
                .enumerate()
                .flat_map(|(i, rank1)| {
                    Card::iter_fine()
                        .skip(i)
                        .map(move |rank2| Deck::from_cards(&[rank1, rank2]))
                })
                .collect()
        } else {
            Card::iter()
                .enumerate()
                .flat_map(|(i, rank1)| {
                    Card::iter()
                        .skip(i)
                        .map(move |rank2| Deck::from_cards(&[rank1, rank2]))
                })
                .collect()
        }
    }

    fn generate_with(strict: bool) -> Vec<DealPattern> {
        let player_patterns = Self::generate_player_patterns(strict);
        // The dealer iterator is a different concrete type for
        // `Card::iter()` vs `Card::iter_fine()`, so we dispatch through a
        // generic helper for static dispatch (avoids `Box<dyn>` allocation).
        if strict {
            Self::generate_inner(Card::iter_fine(), &player_patterns, true)
        } else {
            Self::generate_inner(Card::iter(), &player_patterns, false)
        }
    }

    fn generate_inner<I: Iterator<Item = Card>>(
        dealer_iter: I,
        player_patterns: &[Deck],
        strict: bool,
    ) -> Vec<DealPattern> {
        dealer_iter
            .flat_map(|dealer_card| {
                player_patterns
                    .iter()
                    .map(move |player_pattern| {
                        let player_hand: HandState = if strict {
                            HandState::from_deck_strict(player_pattern)
                        } else {
                            (*player_pattern).into()
                        };
                        let weight = if player_hand.is_pair() { 1 } else { 2 };
                        let all_deck = player_pattern + dealer_card;

                        DealPattern::new(
                            dealer_card,
                            *player_pattern,
                            player_hand,
                            all_deck,
                            weight,
                        )
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    #[must_use]
    pub fn all() -> &'static [DealPattern] {
        &DEAL_PATTERN_REPO
    }

    /// Full pattern list for strict mode (1183 = 91 × 13).
    ///
    /// Uses `Card::iter_fine()` to split `TenRank` so that only same-rank
    /// pairs are classified as Pair via `HandState::from_deck_strict`.
    /// Active under `Rule::strict_ten_pairs = true`.
    #[must_use]
    pub fn all_strict() -> &'static [DealPattern] {
        &DEAL_PATTERN_REPO_STRICT
    }

    /// Returns the pattern slice for a specific dealer
    /// (`dealer_card.index()`, 0..[`DEALER_BUCKETS`]). A contiguous slice
    /// inside `DEAL_PATTERN_REPO`.
    ///
    /// In parallel processing (rayon), the standard pattern is
    /// `(0..DealPattern::DEALER_BUCKETS).into_par_iter().map(DealPattern::for_dealer_at)`.
    ///
    /// # Panics
    ///
    /// Panics on `d >= DEALER_BUCKETS` (= 10).
    #[must_use]
    pub fn for_dealer_at(d: usize) -> &'static [DealPattern] {
        let (s, e) = DEAL_PATTERN_DEALER_RANGES[d];
        &DealPattern::all()[s..e]
    }

    /// Strict-mode variant. Indexed by `Card::fine_index()`
    /// (0..[`DEALER_BUCKETS_STRICT`]).
    ///
    /// # Panics
    ///
    /// Panics on `d >= DEALER_BUCKETS_STRICT` (= 13).
    #[must_use]
    pub fn for_dealer_at_strict(d: usize) -> &'static [DealPattern] {
        let (s, e) = DEAL_PATTERN_DEALER_RANGES_STRICT[d];
        &DealPattern::all_strict()[s..e]
    }

    /// Returns only the patterns for the given dealer up-card (Card-typed
    /// wrapper for [`DealPattern::for_dealer_at`]).
    #[must_use]
    pub fn for_dealer(card: Card) -> &'static [DealPattern] {
        Self::for_dealer_at(card.index())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    // Probability sum tests (test_probability_sum, test_strict_probability_sum)
    // moved out of this crate — they required DeckProb which is no longer
    // part of this crate.

    #[test]
    fn test_generate_deal_patterns() {
        let patterns = DealPattern::generate_with(false);

        let expected_len = 55 * Card::iter().count();
        assert_eq!(patterns.len(), expected_len);

        let mut seen = HashSet::new();
        for pattern in &patterns {
            let entry = (
                pattern.dealer_card,
                pattern.player_pattern,
                pattern.player_hand.clone(),
                pattern.all_deck,
                pattern.weight,
            );
            assert!(seen.insert(entry), "Duplicate pattern found!");
        }
    }

    #[test]
    fn test_generate_strict_patterns_count() {
        let patterns = DealPattern::generate_with(true);
        // 13 × 14 / 2 = 91 player patterns × 13 dealer = 1183
        assert_eq!(patterns.len(), 91 * 13);
    }

    #[test]
    fn test_strict_tj_is_not_pair() {
        let patterns = DealPattern::generate_with(true);
        // The `[V10(T), V10(J)]` pattern should be Hard(20) with weight=2.
        let tj = patterns
            .iter()
            .find(|p| {
                p.player_pattern.v10_of(blackjack_evaluator::TenRank::T) == 1
                    && p.player_pattern.v10_of(blackjack_evaluator::TenRank::J) == 1
            })
            .expect("TJ pattern exists");
        assert!(!tj.player_hand.is_pair(), "TJ should not be pair in strict");
        assert_eq!(tj.weight, 2);
    }

    #[test]
    fn test_strict_tt_is_pair() {
        let patterns = DealPattern::generate_with(true);
        let tt = patterns
            .iter()
            .find(|p| p.player_pattern.v10_of(blackjack_evaluator::TenRank::T) == 2)
            .expect("TT pattern exists");
        assert!(tt.player_hand.is_pair(), "TT should be pair in strict");
        assert_eq!(tt.weight, 1);
    }

    #[test]
    fn test_deal_pattern_properties() {
        let patterns = DealPattern::generate_with(false);

        for pattern in patterns {
            let expected_deck = pattern.player_pattern + pattern.dealer_card;
            assert_eq!(
                pattern.all_deck, expected_deck,
                "All deck does not match expected."
            );

            if pattern.player_hand.is_pair() {
                assert_eq!(pattern.weight, 1, "Weight should be 1 for pairs.");
            } else {
                assert_eq!(pattern.weight, 2, "Weight should be 2 for non-pairs.");
            }
        }
    }

    #[test]
    fn test_all_function() {
        let patterns = DealPattern::all();
        let mut generated_patterns = DealPattern::generate_with(false);
        // `DEAL_PATTERN_REPO` is sorted by dealer index (so `by_dealer`
        // returns a contiguous slice). Sort the generated patterns the
        // same way before comparing.
        generated_patterns.sort_by_key(|p| p.dealer_card.index());

        assert_eq!(patterns.len(), generated_patterns.len());
        assert_eq!(patterns, &generated_patterns);
    }

    #[test]
    fn test_all_sorted_by_dealer_index() {
        let patterns = DealPattern::all();
        for w in patterns.windows(2) {
            assert!(
                w[0].dealer_card.index() <= w[1].dealer_card.index(),
                "DEAL_PATTERN_REPO must be sorted by dealer_card.index()"
            );
        }
    }

    #[test]
    fn test_for_dealer_at_returns_contiguous_slice() {
        // Every pattern in a dealer bucket has the matching dealer index.
        for d in 0..DEALER_BUCKETS {
            for pattern in DealPattern::for_dealer_at(d) {
                assert_eq!(
                    pattern.dealer_card.index(),
                    d,
                    "for_dealer_at({d}) must contain only dealer index = {d}"
                );
            }
        }
        // Total across all buckets matches all().
        let total: usize = (0..DEALER_BUCKETS)
            .map(|d| DealPattern::for_dealer_at(d).len())
            .sum();
        assert_eq!(total, DealPattern::all().len());
    }

    #[test]
    fn test_for_dealer_at_strict_returns_contiguous_slice() {
        for d in 0..DEALER_BUCKETS_STRICT {
            for pattern in DealPattern::for_dealer_at_strict(d) {
                assert_eq!(pattern.dealer_card.fine_index(), d);
            }
        }
        let total: usize = (0..DEALER_BUCKETS_STRICT)
            .map(|d| DealPattern::for_dealer_at_strict(d).len())
            .sum();
        assert_eq!(total, DealPattern::all_strict().len());
    }

}
