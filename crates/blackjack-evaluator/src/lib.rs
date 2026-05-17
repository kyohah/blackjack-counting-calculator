// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 kyohah

//! blackjack-evaluator — primitive data types for blackjack.
//!
//! Provides the building blocks used by the EV computation layer:
//!
//! - [`Card`] — one card's rank (`V2..V10`, `Ace`)
//! - [`HandState`] — hand classification (`Soft` / `Hard` / `Pair` /
//!   `BlackJack` / `Burst`)
//! - [`HandScore`] — numeric hand result (`Value(4..21)` / `BlackJack` /
//!   `Burst`)
//! - [`Deck`] — per-rank card count container (shoe / hand / draw pattern)
//! - Dealer-pattern types ([`DealerHand`], [`HandResult`])

pub mod card;
pub mod dealer_pattern;
pub mod deck;
pub mod hand;

pub use card::{Card, ParseCardError, TenRank};
pub use dealer_pattern::{
    generate_patterns_for_card_with_h17, DealerHand, HandResult, PatternBuilder,
};
pub use deck::Deck;
pub use hand::{HandScore, HandState, HandStateKey};

// External-crate re-exports.
pub use strum::IntoEnumIterator;