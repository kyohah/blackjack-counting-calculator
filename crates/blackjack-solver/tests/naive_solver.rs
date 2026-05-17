// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 kyohah

//! TDD tests for [`NaiveSolver`].
//!
//! Naive impl scope: surrender + Option-semantics + structural trait
//! compliance. Heavy EV computation (hit / stand / `pre_round_ev`) is
//! deferred to external `impl EvSolver` consumers.

use blackjack_evaluator::{Card, Deck, HandScore, HandState, TenRank};
use blackjack_solver::{
    EvSolver, GameState, NaiveSolver, Rule, RuleBuilder, Surrender, SurrenderScope,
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
// Structural — naive doesn't compute the full play tree
// ─────────────────────────────────────────────────────────────────────────

#[test]
#[should_panic(expected = "Naive impl does not compute")]
fn naive_stand_is_unimplemented() {
    let solver = NaiveSolver;
    let state = make_state(
        classic_no_surrender(),
        Card::V6,
        &[Card::V10(TenRank::T), Card::V9],
    );
    // Naive only handles surrender / Option availability; full EV math is
    // delegated to external `impl EvSolver` consumers.
    let _ = solver.ev_stand(&state);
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