// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 kyohah

//! Minimal walkthrough of the public `blackjack-solver` API.
//!
//! Run with:
//! ```bash
//! cargo run --example basic -p blackjack-solver
//! ```

use blackjack_evaluator::{Card, Deck, HandState, TenRank};
use blackjack_solver::{
    EvSolver, GameState, NaiveSolver, Rule, RuleBuilder, Surrender, SurrenderScope,
};

fn main() {
    // 1. Build a rule. Either pick a preset:
    let _vegas = Rule::vegas_strip_s17();
    let _macau = Rule::macau_standard();

    // ... or compose with RuleBuilder.
    let rule = RuleBuilder::new()
        .surrender(Surrender::Late(SurrenderScope::All))
        .build();

    // 2. Construct the GameState for the hand you want to solve.
    let dealer_up = Card::V10(TenRank::T);
    let player = HandState::from_cards(&[Card::V10(TenRank::T), Card::V6]);
    let state = GameState {
        rule,
        dealer_card: dealer_up,
        player_hand: player,
        deck: Deck::new(8),
        player_card_count: 2,
        split_count: 0,
    };

    // 3. Solve. `NaiveSolver` is the bundled reference impl; for production
    //    speed write your own `impl EvSolver`.
    let solver = NaiveSolver;

    println!("=== 16 vs T ===");

    match solver.ev_surrender(&state) {
        Some(ev) => println!("Surrender EV: {ev}  (=  -0.5)"),
        None => println!("Surrender not available under this rule"),
    }

    match solver.ev_double(&state).expect("ev_double") {
        Some(ev) => println!("Double EV:    {ev}"),
        None => println!("Double:       unavailable (3+ cards / DAS off / etc.)"),
    }

    match solver.ev_split(&state).expect("ev_split") {
        Some(ev) => println!("Split EV:     {ev}"),
        None => println!("Split:        unavailable (not a pair / resplit cap)"),
    }

    println!();
    println!("Note: ev_stand / ev_hit / ev / pre_round_ev are unimplemented");
    println!("in NaiveSolver. Plug in your own impl for the full play tree.");
}