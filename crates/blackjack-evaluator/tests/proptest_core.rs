// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 kyohah

//! Property-based tests: Category E — type-level invariants.
//!
//! - E1: `Deck::len()` equals the sum of per-rank counts.
//! - E2: `HandState::push(Ace)` Ace-demotion logic on the Hard state.

use blackjack_evaluator::{Card, Deck, HandScore, HandState, TenRank};
use proptest::prelude::*;

/// A realistic per-rank card count (0..=8).
fn arb_rank_count() -> impl Strategy<Value = usize> {
    0usize..=8
}

/// Generate a physically-plausible Deck (each rank 0..=8 cards;
/// v10 split by `TenRank`).
fn arb_deck() -> impl Strategy<Value = Deck> {
    (
        arb_rank_count(), // v2
        arb_rank_count(), // v3
        arb_rank_count(), // v4
        arb_rank_count(), // v5
        arb_rank_count(), // v6
        arb_rank_count(), // v7
        arb_rank_count(), // v8
        arb_rank_count(), // v9
        [arb_rank_count(), arb_rank_count(), arb_rank_count(), arb_rank_count()],
        arb_rank_count(), // ace
    )
        .prop_map(|(v2, v3, v4, v5, v6, v7, v8, v9, v10_arr, ace)| {
            Deck::from_counts(v2, v3, v4, v5, v6, v7, v8, v9, v10_arr, ace)
        })
}

/// Generate any Card (10 variants; V10 represented by `TenRank::T`).
fn arb_card_coarse() -> impl Strategy<Value = Card> {
    prop_oneof![
        Just(Card::V2),
        Just(Card::V3),
        Just(Card::V4),
        Just(Card::V5),
        Just(Card::V6),
        Just(Card::V7),
        Just(Card::V8),
        Just(Card::V9),
        Just(Card::V10(TenRank::T)),
        Just(Card::Ace),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 256,
        max_shrink_iters: 1000,
        ..ProptestConfig::default()
    })]

    /// E1: `Deck::len()` equals the sum of all per-rank counts.
    #[test]
    fn e1_deck_len_equals_sum(deck in arb_deck()) {
        let expected = deck.v2() + deck.v3() + deck.v4() + deck.v5() + deck.v6()
            + deck.v7() + deck.v8() + deck.v9() + deck.v10_total() + deck.ace();
        prop_assert_eq!(deck.len(), expected);
    }

    /// E2: `HandState::push(Ace)` demotion logic on Hard.
    ///
    /// - On `Hard(v)`: push Ace yields `Soft(v+11)` when `v + 11 <= 21`,
    ///   otherwise `Hard(v+1)` (becomes Burst when `v+1 > 21`).
    #[test]
    fn e2_push_ace_on_hard(v in 2usize..=21) {
        let mut hand = HandState::Hard(HandScore::Value(v));
        hand.push(Card::Ace);
        let expected = if v + 11 <= 21 {
            HandState::Soft(HandScore::Value(v + 11))
        } else if v + 1 > 21 {
            HandState::Hard(HandScore::Burst)
        } else {
            HandState::Hard(HandScore::Value(v + 1))
        };
        prop_assert_eq!(hand, expected);
    }

    /// E2b: `HandState::push(card)` on Hard(v) for non-Ace cards.
    #[test]
    fn e2b_push_non_ace_on_hard(v in 2usize..=21, card in arb_card_coarse()) {
        prop_assume!(card != Card::Ace);
        let mut hand = HandState::Hard(HandScore::Value(v));
        hand.push(card);
        let new_v = v + card.value();
        let expected = if new_v > 21 {
            HandState::Hard(HandScore::Burst)
        } else {
            HandState::Hard(HandScore::Value(new_v))
        };
        prop_assert_eq!(hand, expected);
    }
}
