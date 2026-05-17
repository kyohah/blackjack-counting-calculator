// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 kyohah

//! Domain types — Rule, Variant, DealPattern.

pub mod deal_pattern;
pub mod rule;

pub use deal_pattern::DealPattern;
pub use rule::{
    AceSplitPolicy, Always6, Decks, DoubleConfig, DoubleRange, FreeBet, Infinite, Lightning,
    LightningMultipliers, MaxSplits, Payout, Peek, PeekSurrenderConfig, Power, Rule, RuleBuilder,
    RuleParams, SplitConfig, Standard, Surrender, SurrenderScope, Variant,
};