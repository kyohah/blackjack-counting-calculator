// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 kyohah

/// Errors returned from EV computation.
///
/// `Clone` / `PartialEq` are intentionally not derived — engines that wrap
/// `std::io::Error` (e.g. the a production EvSolver impl checkpoint feature) won't
/// have those impls. External code does not require clone / eq on this type.
#[derive(Debug, thiserror::Error)]
pub enum BjcError {
    /// Computation was cancelled (via cooperative cancellation token).
    #[error("Operation was cancelled")]
    Cancelled,
}