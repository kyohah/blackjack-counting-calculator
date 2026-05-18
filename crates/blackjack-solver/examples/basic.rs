// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 kyohah

//! Minimal walkthrough of the public `blackjack-solver` API.
//!
//! Run with:
//! ```bash
//! cargo run --example basic -p blackjack-solver --release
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

    println!("=== 16 vs T (8-deck S17, late surrender available) ===");

    let stand = solver.ev_stand(&state).expect("ev_stand");
    let hit = solver.ev_hit(&state).expect("ev_hit");
    let surrender = solver.ev_surrender(&state).expect("surrender available");
    let best = solver.ev(&state).expect("ev");

    println!("Stand EV:     {stand}");
    println!("Hit   EV:     {hit}");
    println!("Surrender EV: {surrender}");
    println!("---");
    println!("Best action EV: {best}");

    if let Some(d) = solver.ev_double(&state).expect("ev_double") {
        println!("(double available at {d})");
    }
    if let Some(s) = solver.ev_split(&state).expect("ev_split") {
        println!("(split available at {s})");
    }
}
