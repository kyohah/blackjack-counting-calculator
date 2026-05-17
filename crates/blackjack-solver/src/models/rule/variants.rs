// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 kyohah

//! Struct definitions for each arm of the `Variant` enum.
//!
//! This file holds the pure data definitions only. Per-variant behavior
//! (if any) is implemented by downstream `EvSolver` impls.

use blackjack_evaluator::{Card, HandScore};
use serde::{Deserialize, Serialize};

/// Standard (Classic) variant — no special rules.
///
/// Used for Evolution Classic and any custom Standard rule. Use
/// [`Infinite`] for Infinite Blackjack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Standard;

/// Infinite variant — hard total >= 17 cannot be hit.
///
/// Used by Evolution Infinite Blackjack. Same as Standard except for the
/// hit restriction (EV calc, payouts unchanged). Hard-17 stop is a fixed
/// Evolution spec, so this carries no configurable state (unit struct).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Infinite;

/// Free Bet variant — free double on hard 9/10/11 + free split on
/// non-V10 pairs + dealer-22 push.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct FreeBet;

/// Power variant — 9 and 10 removed from each deck + triple / quadruple down.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Power;

/// Winning-total multipliers for Lightning Blackjack.
///
/// Evolution Lightning sets an independent random multiplier (2x–25x)
/// per winning-total category each round.
///
/// | Field | Wins this total |
/// |---|---|
/// | `m_le_17` | total 4..=17 |
/// | `m_18` | total 18 |
/// | `m_19` | total 19 |
/// | `m_20` | total 20 |
/// | `m_21` | total 21 (non-BJ) |
/// | `m_bj` | BJ |
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct LightningMultipliers {
    pub m_le_17: usize,
    pub m_18: usize,
    pub m_19: usize,
    pub m_20: usize,
    pub m_21: usize,
    pub m_bj: usize,
}

impl LightningMultipliers {
    /// Same multiplier for every category. Kept for compatibility with
    /// the older `Lightning { multiplier: m }` API.
    #[must_use]
    pub const fn uniform(m: usize) -> Self {
        Self {
            m_le_17: m,
            m_18: m,
            m_19: m,
            m_20: m,
            m_21: m,
            m_bj: m,
        }
    }

    /// Return the multiplier for the player's final total.
    #[must_use]
    // HandScore is a Copy enum. by-value is idiomatic in const fn (no need
    // to take a reference).
    #[allow(clippy::needless_pass_by_value)]
    pub const fn for_hand(&self, score: HandScore) -> usize {
        match score {
            HandScore::BlackJack => self.m_bj,
            HandScore::Value(v) if v <= 17 => self.m_le_17,
            HandScore::Value(18) => self.m_18,
            HandScore::Value(19) => self.m_19,
            HandScore::Value(20) => self.m_20,
            HandScore::Value(21) => self.m_21,
            // Burst / Value(22+) never win — return arbitrary 0.
            _ => 0,
        }
    }
}

/// Lightning variant — multiplier table earned in the previous winning
/// round is applied to the current round.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Lightning {
    /// Per-total-category multipliers.
    pub multipliers: LightningMultipliers,
}

/// Always6 variant — fixed dealer first card + reduced regular-win payout.
///
/// Captures the two distinctive features of Evolution Always 6 Blackjack:
/// 1. Dealer's up card is always `dealer_card` (typically V6), drawn
///    outside the shoe.
/// 2. Regular wins pay `win_payout` (typically 0.61:1); blackjacks still
///    pay the standard 3:2.
///
/// BJ payout uses `Rule::payouts.blackjack`; the variant doesn't override it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Always6 {
    /// Fixed dealer card (typically `Card::V6`).
    pub dealer_card: Card,
    /// Regular-win payout (Always 6 typical: 0.61:1 =
    /// `Payout::custom(61, 100)`). Does not affect BJ payout.
    pub win_payout: crate::models::rule::Payout,
}

impl Always6 {
    /// Default configuration for Evolution Always 6 Blackjack
    /// (dealer V6, 0.61:1 payout).
    #[must_use]
    pub fn evolution() -> Self {
        Self {
            dealer_card: Card::V6,
            win_payout: crate::models::rule::Payout::custom(61, 100),
        }
    }
}
