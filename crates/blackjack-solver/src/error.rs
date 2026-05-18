// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 kyohah

/// Errors returned from EV computation.
///
/// `Clone` / `PartialEq` are intentionally not derived — implementations
/// may carry non-cloneable error sources (e.g. `std::io::Error` from
/// checkpoint paths). External code does not require clone / eq on this
/// type.
#[derive(Debug, thiserror::Error)]
pub enum BjcError {
    /// Computation was cancelled (via cooperative cancellation token).
    #[error("Operation was cancelled")]
    Cancelled,

    /// Implementation does not support this rule / state combination,
    /// or the caller passed an invalid state (e.g. asking for `ev_hit`
    /// when the hand has already busted).
    #[error("{0}")]
    Other(String),
}
