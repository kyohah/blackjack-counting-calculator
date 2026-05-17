// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 kyohah

//! blackjack-solver — public API surface for blackjack EV computation.
//!
//! This crate defines the [`EvSolver`] / [`PreRoundEvSolver`] traits and the
//! shared [`EvResult`] type (exact rational arithmetic). A minimal
//! [`reference::NaiveSolver`] implementation is bundled so the crate is
//! usable standalone for small cases.
//!
//! Performance-oriented implementations — composition-dependent EV,
//! Nairn's exact split algorithm, ML-pruned search, f64 fast paths — can
//! be written as standalone `impl EvSolver` against this trait surface.
//!
//! # Module layout
//!
//! - [`traits`]: `EvSolver`, `PreRoundEvSolver`, `GameState`
//! - [`reference`][mod@reference]: `NaiveSolver` — rational-only reference implementation
//! - [`models`]: `Rule`, `Variant`, `DealPattern`, `DealerTotalProb`
//! - [`error`]: the [`BjcError`] type
//!
//! [`BjcError`]: error::BjcError
//! - [`mem`]: RSS measurement helper (debug)

// Doc text occasionally contains symbols that trigger clippy::doc_markdown
// false positives; allow at crate level.
#![allow(clippy::doc_markdown)]

// ── Modules ──
pub mod error;
pub mod mem;
pub mod models;
pub mod reference;
pub mod traits;

// ── Re-exports: blackjack-evaluator primitives ──
pub use blackjack_evaluator::{Card, Deck, HandScore, HandState, IntoEnumIterator, TenRank};

// ── Re-exports: error ──
pub use error::BjcError;

// ── Re-exports: domain types ──
pub use models::DealPattern;

// Rule core
pub use models::{Rule, RuleBuilder, RuleParams};

// Variant newtypes
pub use models::{
    Always6, FreeBet, Infinite, Lightning, LightningMultipliers, Power, Standard, Variant,
};

// Rule flag enums / helper types
pub use models::{
    AceSplitPolicy, Decks, DoubleConfig, DoubleRange, MaxSplits, Payout, Peek,
    PeekSurrenderConfig, SplitConfig, Surrender, SurrenderScope,
};

// ── Re-exports: trait API + reference impl ──
pub use reference::NaiveSolver;
pub use traits::{EvSolver, GameState, PreRoundEvSolver};

// ── EvResult — always rational (no feature gate; f64 paths can live inside an external EvSolver impl) ──

/// EV computation result. Always exact rational (`Ratio<BigInt>`) at the
/// trait boundary. An `impl EvSolver` may compute internally in f64 for
/// performance and convert to `EvResult` at return time.
pub type EvResult = num_rational::Ratio<num::bigint::BigInt>;