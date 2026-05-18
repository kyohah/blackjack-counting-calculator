// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 kyohah

//! Tests for [`NaiveSolver`]: surrender semantics, action availability,
//! and exact-rational EV for Standard-variant scenarios.

use blackjack_evaluator::{Card, Deck, HandScore, HandState, TenRank};
use blackjack_solver::{
    EvSolver, GameState, NaiveSolver, Rule, RuleBuilder, RoundEvSolver, Surrender,
    SurrenderScope,
};
use num::bigint::BigInt;
use num_rational::Ratio;

fn classic_no_surrender() -> Rule {
    Rule::default()
}

fn classic_late_surrender_all() -> Rule {
    RuleBuilder::new()
        .surrender(Surrender::Late(SurrenderScope::All))
        .build()
}

fn make_state(rule: Rule, dealer: Card, player_cards: &[Card]) -> GameState {
    let hand = HandState::from_cards(player_cards);
    let deck = Deck::new(8);
    GameState {
        rule,
        dealer_card: dealer,
        player_hand: hand,
        deck,
        player_card_count: player_cards.len(),
        split_count: 0,
    }
}

// ─────────────────────────────────────────────────────────────────────────
// Surrender
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn surrender_returns_none_when_rule_forbids() {
    let solver = NaiveSolver;
    let state = make_state(
        classic_no_surrender(),
        Card::V10(TenRank::T),
        &[Card::V10(TenRank::T), Card::V6],
    );
    assert!(solver.ev_surrender(&state).is_none());
}

#[test]
fn surrender_returns_minus_half_when_rule_allows() {
    let solver = NaiveSolver;
    let state = make_state(
        classic_late_surrender_all(),
        Card::V10(TenRank::T),
        &[Card::V10(TenRank::T), Card::V6],
    );
    let ev = solver.ev_surrender(&state).expect("surrender should be Some");
    assert_eq!(ev, Ratio::new(BigInt::from(-1), BigInt::from(2)));
}

#[test]
fn surrender_unavailable_with_three_or_more_cards() {
    let solver = NaiveSolver;
    let state = make_state(
        classic_late_surrender_all(),
        Card::V10(TenRank::T),
        &[Card::V5, Card::V5, Card::V6],
    );
    // 3+ cards = not initial 2 = surrender unavailable
    assert!(solver.ev_surrender(&state).is_none());
}

// ─────────────────────────────────────────────────────────────────────────
// Double availability
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn double_unavailable_with_three_or_more_cards() {
    let solver = NaiveSolver;
    let state = make_state(
        classic_no_surrender(),
        Card::V6,
        &[Card::V5, Card::V5, Card::V3],
    );
    let result = solver.ev_double(&state).expect("no cancellation");
    assert!(result.is_none(), "double must be None after hit");
}

// ─────────────────────────────────────────────────────────────────────────
// Split availability
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn split_unavailable_for_non_pair() {
    let solver = NaiveSolver;
    let state = make_state(
        classic_no_surrender(),
        Card::V6,
        &[Card::V5, Card::V7], // not a pair
    );
    let result = solver.ev_split(&state).expect("no cancellation");
    assert!(result.is_none(), "split must be None on non-pair");
}

#[test]
fn hand_state_pair_detected() {
    // Sanity check that the underlying HandState correctly classifies pairs.
    let hand = HandState::from_cards(&[Card::V8, Card::V8]);
    assert!(hand.is_pair());
}

// ─────────────────────────────────────────────────────────────────────────
// Stand EV — sanity checks against known scenarios
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn stand_19_vs_6_is_positive() {
    // Player hard 19 against dealer up 6 (dealer's worst card): solidly +EV.
    let solver = NaiveSolver;
    let state = make_state(
        classic_no_surrender(),
        Card::V6,
        &[Card::V10(TenRank::T), Card::V9],
    );
    let ev = solver.ev_stand(&state).expect("standard variant");
    assert!(ev > Ratio::from_integer(BigInt::ZERO), "stand 19 vs 6 should be +EV, got {ev}");
}

#[test]
fn stand_12_vs_t_is_negative() {
    // Player hard 12 against dealer up T: player loses on most outcomes.
    let solver = NaiveSolver;
    let state = make_state(
        classic_no_surrender(),
        Card::V10(TenRank::T),
        &[Card::V7, Card::V5],
    );
    let ev = solver.ev_stand(&state).expect("standard variant");
    assert!(ev < Ratio::from_integer(BigInt::ZERO), "stand 12 vs T should be -EV, got {ev}");
}

#[test]
fn stand_player_blackjack_high_positive() {
    // Player BJ — paid 3:2 unless dealer also has BJ. Net EV close to +3/2.
    let solver = NaiveSolver;
    let state = make_state(
        classic_no_surrender(),
        Card::V6,
        &[Card::Ace, Card::V10(TenRank::T)],
    );
    let ev = solver.ev_stand(&state).expect("standard variant");
    // Dealer up 6, no peek needed, no dealer BJ possible → exactly +3/2.
    assert_eq!(ev, Ratio::new(BigInt::from(3), BigInt::from(2)));
}

// ─────────────────────────────────────────────────────────────────────────
// Hit / Double / Split EV smoke tests
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn hit_then_evaluate_does_not_panic() {
    let solver = NaiveSolver;
    let state = make_state(
        classic_no_surrender(),
        Card::V6,
        &[Card::V7, Card::V5], // hard 12
    );
    let _ev = solver.ev_hit(&state).expect("ev_hit on hard 12");
}

#[test]
fn double_11_vs_6_beats_stand() {
    let solver = NaiveSolver;
    let state = make_state(
        classic_no_surrender(),
        Card::V6,
        &[Card::V5, Card::V6], // hard 11
    );
    let stand = solver.ev_stand(&state).expect("stand");
    let double = solver
        .ev_double(&state)
        .expect("standard variant")
        .expect("double available on 11");
    assert!(double > stand, "double 11 vs 6 should beat stand: double={double}, stand={stand}");
}

#[test]
fn split_88_vs_t_returns_some() {
    let solver = NaiveSolver;
    let state = make_state(
        classic_no_surrender(),
        Card::V10(TenRank::T),
        &[Card::V8, Card::V8],
    );
    let split = solver
        .ev_split(&state)
        .expect("standard variant")
        .expect("split available on pair");
    // Should be finite and < 0 (88 vs T is still a losing play even split).
    assert!(split < Ratio::from_integer(BigInt::ZERO), "split 88 vs T is -EV, got {split}");
}

#[test]
fn ev_returns_max_action_value() {
    // 16 vs T with late surrender available: -1/2 surrender should be the best.
    let solver = NaiveSolver;
    let state = make_state(
        classic_late_surrender_all(),
        Card::V10(TenRank::T),
        &[Card::V10(TenRank::T), Card::V6],
    );
    let ev = solver.ev(&state).expect("standard variant");
    // Surrender = -1/2; should match because stand/hit are both worse.
    assert_eq!(ev, Ratio::new(BigInt::from(-1), BigInt::from(2)));
}

// ─────────────────────────────────────────────────────────────────────────
// Round EV
// ─────────────────────────────────────────────────────────────────────────

/// Full round-EV enumeration. **Slow** — single-deck with naive rational
/// recursion takes 5-10 minutes. Tagged `#[ignore]` so `cargo test`
/// stays fast; run explicitly with:
///
/// ```bash
/// cargo test --test naive_solver --release -- --ignored round_ev
/// ```
#[test]
#[ignore = "slow (single-deck rational enumeration takes minutes)"]
fn round_ev_single_deck_in_house_edge_range() {
    let solver = NaiveSolver;
    let rule = Rule::single_deck_standard();
    let deck = Deck::new(1);
    let ev = solver.round_ev(&rule, &deck).expect("standard variant");
    let abs = if ev < Ratio::from_integer(BigInt::ZERO) { -ev.clone() } else { ev.clone() };
    let bound = Ratio::new(BigInt::from(5), BigInt::from(100));
    assert!(abs < bound, "round_ev out of sanity band: {ev}");
}

/// Fast `round_ev` smoke test on a minimal synthetic deck so CI
/// exercises the enumeration path without taking minutes.
#[test]
fn round_ev_minimal_deck_runs() {
    use blackjack_solver::{Card, Decks, TenRank};
    let solver = NaiveSolver;
    let rule = RuleBuilder::new().decks(Decks::One).build();
    // Build a stripped deck (8 cards total) to keep enumeration tractable.
    let mut deck = Deck::default();
    for _ in 0..2 { deck += Card::V10(TenRank::T); }
    for _ in 0..2 { deck += Card::Ace; }
    for _ in 0..2 { deck += Card::V6; }
    for _ in 0..2 { deck += Card::V7; }
    let ev = solver.round_ev(&rule, &deck).expect("standard variant");
    // The synthetic deck biases distributions; we only check the call returns.
    let _ = ev;
}

// ─────────────────────────────────────────────────────────────────────────
// Non-Standard variants → BjcError::Other
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn power_variant_returns_error() {
    let solver = NaiveSolver;
    let rule = Rule::evolution_power();
    let state = make_state_with_rule(rule, Card::V6, &[Card::V7, Card::V5]);
    assert!(solver.ev_stand(&state).is_err());
    assert!(solver.ev(&state).is_err());
}

fn make_state_with_rule(rule: Rule, dealer: Card, player_cards: &[Card]) -> GameState {
    let hand = HandState::from_cards(player_cards);
    let deck = rule.initial_deck();
    GameState {
        rule,
        dealer_card: dealer,
        player_hand: hand,
        deck,
        player_card_count: player_cards.len(),
        split_count: 0,
    }
}

#[test]
fn deal_pattern_types_exposed() {
    // Smoke: domain types in the public API surface compile.
    use blackjack_solver::{DealPattern, Decks, Standard, Variant};
    let _: HandState = HandState::Hard(HandScore::Value(20));
    let _: Decks = Decks::Eight;
    let _: Variant = Variant::Standard(Standard);
    // Constructing a DealPattern instance directly would require generators
    // from the engine; just verify the type is exported.
    let _: Option<DealPattern> = None;
}