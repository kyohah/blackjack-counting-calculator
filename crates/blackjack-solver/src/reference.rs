// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 kyohah

//! Minimal reference implementation of [`EvSolver`] / [`PreRoundEvSolver`].
//!
//! Scope: surrender + Option-semantics (double / split availability checks)
//! using exact rational arithmetic. Full EV computation (stand / hit /
//! pre-round) is delegated to a production-grade EvSolver impl. Calling
//! the heavy methods on `NaiveSolver` panics with a clear message so
//! consumers can plug in a production EvSolver impl instead.
//!
//! This impl exists so `blackjack-solver` is usable standalone for the
//! cases it does cover, demonstrates the trait API, and gives downstream
//! crates something to test against without pulling the engine.

use blackjack_evaluator::Deck;
use num::bigint::BigInt;
use num_rational::Ratio;

use crate::error::BjcError;
use crate::models::Rule;
use crate::traits::{EvSolver, GameState, PreRoundEvSolver};
use crate::EvResult;

/// Reference [`EvSolver`] / [`PreRoundEvSolver`] implementation. See module
/// docs for scope.
#[derive(Debug, Default, Clone, Copy)]
pub struct NaiveSolver;

impl EvSolver for NaiveSolver {
    fn ev(&self, _state: &GameState) -> Result<EvResult, BjcError> {
        unimplemented!("Naive impl does not compute the full play tree. Plug in a production-grade EvSolver impl.")
    }

    fn ev_stand(&self, _state: &GameState) -> Result<EvResult, BjcError> {
        unimplemented!("Naive impl does not compute dealer distribution. Plug in a production-grade EvSolver impl.")
    }

    fn ev_hit(&self, _state: &GameState) -> Result<EvResult, BjcError> {
        unimplemented!("Naive impl does not compute the hit subtree. Plug in a production-grade EvSolver impl.")
    }

    fn ev_double(&self, state: &GameState) -> Result<Option<EvResult>, BjcError> {
        // Double is only legal on the initial two cards.
        if state.player_card_count != 2 {
            return Ok(None);
        }
        // Available but value not computed in naive — engine handles the math.
        Ok(None)
    }

    fn ev_split(&self, state: &GameState) -> Result<Option<EvResult>, BjcError> {
        // Split requires a pair on the initial 2 cards.
        if state.player_card_count != 2 || !state.player_hand.is_pair() {
            return Ok(None);
        }
        Ok(None)
    }

    fn ev_surrender(&self, state: &GameState) -> Option<EvResult> {
        // Surrender is only offered on the initial 2 cards.
        if state.player_card_count != 2 {
            return None;
        }
        if !surrender_allowed(&state.rule, state.dealer_card) {
            return None;
        }
        // Surrender forfeits half the stake — exact -1/2.
        Some(Ratio::new(BigInt::from(-1), BigInt::from(2)))
    }
}

impl PreRoundEvSolver for NaiveSolver {
    fn pre_round_ev(&self, _rule: &Rule, _deck: &Deck) -> Result<EvResult, BjcError> {
        unimplemented!(
            "Naive impl does not enumerate dealer patterns × player actions. Plug in a production-grade EvSolver impl."
        )
    }
}

// ─────────────────────────────────────────────────────────────────────────
// Helpers
// ─────────────────────────────────────────────────────────────────────────

/// Whether the rule offers surrender against the given dealer up-card.
/// Mirrors the `peek_surrender` config interpretation in any EvSolver impl.
fn surrender_allowed(rule: &Rule, dealer_card: blackjack_evaluator::Card) -> bool {
    use crate::models::rule::{Surrender, SurrenderScope};
    use blackjack_evaluator::Card;

    let scope_offers = |scope: SurrenderScope| match scope {
        SurrenderScope::All => true,
        SurrenderScope::AceOnly => matches!(dealer_card, Card::Ace),
        SurrenderScope::TenOnly => matches!(dealer_card, Card::V10(_)),
        SurrenderScope::AceOrTen => {
            matches!(dealer_card, Card::Ace | Card::V10(_))
        }
    };

    match rule.peek_surrender.surrender {
        Surrender::None => false,
        Surrender::Early(scope) | Surrender::Late(scope) => scope_offers(scope),
        // OriginalBetOnly is a peek-dependent partial-surrender (some Asian
        // tables). Treat as available against all up-cards; external solvers
        // implements the half-bet vs full-bet payoff distinction.
        Surrender::OriginalBetOnly => true,
    }
}