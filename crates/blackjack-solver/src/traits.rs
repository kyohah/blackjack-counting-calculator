// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 kyohah

//! Public trait API surface for blackjack EV computation.
//!
//! `blackjack-solver` defines the trait + the types it operates on; the
//! bundled `NaiveSolver` in [`crate::reference`] covers the easy cases.
//! Performance-oriented implementations (composition-dependent search,
//! Nairn split, ML pruning, f64 fast paths) can be written as standalone
//! `impl EvSolver` against the same trait surface.
//!
//! # Design
//!
//! - All EVs are returned as [`EvResult`] (`Ratio<BigInt>`) — exact rational
//!   arithmetic, no floating-point precision loss.
//! - Per-action methods: `stand` and `hit` are always defined; `double`,
//!   `split`, `surrender` return `Option` because they may not be available
//!   in a given state.
//! - All fallible methods return [`BjcError`] for cancellation / checkpoint
//!   failures so implementations can plug in long-running computation.

use blackjack_evaluator::{Card, Deck, HandState};

use crate::error::BjcError;
use crate::models::Rule;
use crate::EvResult;

/// Self-contained owned game state passed to [`EvSolver`].
///
/// All fields are owned (no borrowed references) so callers can construct
/// independent states and call into solvers without lifetime juggling.
#[derive(Debug, Clone)]
pub struct GameState {
    /// Rule variant in effect.
    pub rule: Rule,
    /// Dealer's visible up-card.
    pub dealer_card: Card,
    /// Player's current hand.
    pub player_hand: HandState,
    /// Remaining shoe composition.
    pub deck: Deck,
    /// Number of cards the player currently holds.
    pub player_card_count: usize,
    /// Number of splits already performed (0 = pre-split).
    pub split_count: usize,
}

/// Compute the expected value of player actions for a given [`GameState`].
///
/// Implementations range from naive rational enumeration (slow but exact)
/// to composition-dependent / ML-pruned engines (fast). The trait is the
/// stable boundary between the public API and any underlying algorithm.
pub trait EvSolver {
    /// Maximum EV across all valid actions in this state (the "optimal play"
    /// EV that drives long-run RTP).
    ///
    /// # Errors
    ///
    /// Returns [`BjcError`] when the implementation cannot evaluate the
    /// state (e.g. unsupported rule, invalid input).
    fn ev(&self, state: &GameState) -> Result<EvResult, BjcError>;

    /// EV of standing on the current hand.
    ///
    /// # Errors
    ///
    /// Returns [`BjcError`] when the implementation cannot evaluate the
    /// state.
    fn ev_stand(&self, state: &GameState) -> Result<EvResult, BjcError>;

    /// EV of drawing one more card (hit). Includes the recursive sub-tree
    /// of subsequent actions in optimal play.
    ///
    /// # Errors
    ///
    /// Returns [`BjcError`] when the implementation cannot evaluate the
    /// state.
    fn ev_hit(&self, state: &GameState) -> Result<EvResult, BjcError>;

    /// EV of doubling down. Returns `Ok(None)` if the rule / state does
    /// not allow a double (e.g. > 2 cards, post-split with no DAS).
    ///
    /// # Errors
    ///
    /// Returns [`BjcError`] when the implementation cannot evaluate the
    /// state.
    fn ev_double(&self, state: &GameState) -> Result<Option<EvResult>, BjcError>;

    /// EV of splitting the current pair. Returns `Ok(None)` when split
    /// is unavailable (non-pair hand, resplit cap reached, etc.).
    ///
    /// # Errors
    ///
    /// Returns [`BjcError`] when the implementation cannot evaluate the
    /// state.
    fn ev_split(&self, state: &GameState) -> Result<Option<EvResult>, BjcError>;

    /// EV of late surrender. Synchronous lookup (no cancellation path).
    /// Returns `None` when surrender is not offered by the rule.
    fn ev_surrender(&self, state: &GameState) -> Option<EvResult>;
}

/// Pre-round (no cards dealt yet) EV: expectation over all initial dealings
/// for a given rule + deck composition. This is the figure used to publish
/// RTP / house edge per rule variant.
pub trait PreRoundEvSolver {
    /// Expected value of the next round before any card is dealt. Includes
    /// the dealer-pattern distribution + optimal player decisions across
    /// every possible (player hand, dealer up-card) pair.
    ///
    /// # Errors
    ///
    /// Returns [`BjcError`] when the implementation cannot evaluate the
    /// rule / deck combination.
    fn pre_round_ev(&self, rule: &Rule, deck: &Deck) -> Result<EvResult, BjcError>;
}