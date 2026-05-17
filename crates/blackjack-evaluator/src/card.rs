// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 kyohah

//! Card rank type.

use serde::{Deserialize, Serialize};
use std::str::FromStr;
use strum::IntoEnumIterator;

/// Internal rank of a 10-value card (10 / J / Q / K).
///
/// For hand evaluation all four have `value() == 10`, but the strict
/// split-pair rule (`strict_ten_pairs`) needs to distinguish TT / JJ /
/// QQ / KK from mixed pairs like TJ.
///
/// # Parsing from string
///
/// ```
/// use blackjack_evaluator::TenRank;
///
/// assert_eq!("T".parse::<TenRank>().unwrap(), TenRank::T);
/// assert_eq!("J".parse::<TenRank>().unwrap(), TenRank::J);
/// ```
#[derive(
    Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Clone, Copy, Serialize, Deserialize,
    strum::EnumIter,
)]
pub enum TenRank {
    /// 10
    T,
    /// Jack
    J,
    /// Queen
    Q,
    /// King
    K,
}

impl FromStr for TenRank {
    type Err = ParseCardError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "10" | "V10" | "T" => Ok(TenRank::T),
            "J" => Ok(TenRank::J),
            "Q" => Ok(TenRank::Q),
            "K" => Ok(TenRank::K),
            _ => Err(ParseCardError {
                invalid_value: s.to_string(),
            }),
        }
    }
}

/// A blackjack card rank.
///
/// Only the value matters in blackjack — suits are ignored. 10, J, Q, K
/// are represented as `V10(TenRank)` — **same numeric value 10, but the
/// inner rank is distinguished**. Previously these were collapsed into a
/// single `V10`; they're now split because strict-mode split detection
/// needs to differentiate `TenRank`.
///
/// # Card values
///
/// - `Ace`: 11 or 1 (chosen automatically based on context)
/// - `V2`..`V9`: face value
/// - `V10(TenRank)`: 10 (T / J / Q / K)
///
/// # `iter` vs `iter_fine`
///
/// - [`Card::iter`] — returns 10 variants (`V10(TenRank::T)` represents
///   the `V10` group). Used by `Deck::to_array()` and any `[_; 10]`
///   code path. Default EV computation uses this iterator.
/// - [`Card::iter_fine`] — returns 13 variants (expands `V10` into its
///   4 ranks). Use only when `TenRank` distinction matters, e.g., strict
///   mode pattern generation.
///
/// # Parsing from string
///
/// ```
/// use blackjack_evaluator::{Card, TenRank};
///
/// let ace: Card = "A".parse().unwrap();
/// let ten: Card = "T".parse().unwrap();
/// let jack: Card = "J".parse().unwrap();
/// assert_eq!(ten, Card::V10(TenRank::T));
/// assert_eq!(jack, Card::V10(TenRank::J));
/// assert_ne!(ten, jack); // distinguished at the type level
/// ```
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Clone, Copy, Serialize, Deserialize)]
pub enum Card {
    /// 2
    V2,
    /// 3
    V3,
    /// 4
    V4,
    /// 5
    V5,
    /// 6
    V6,
    /// 7
    V7,
    /// 8
    V8,
    /// 9
    V9,
    /// 10-value card (T / J / Q / K).
    V10(TenRank),
    /// Ace (11 or 1).
    Ace,
}

impl Card {
    /// Card value (Ace counted as 11).
    #[must_use]
    pub fn value(&self) -> usize {
        match self {
            Card::Ace => 11,
            Card::V2 => 2,
            Card::V3 => 3,
            Card::V4 => 4,
            Card::V5 => 5,
            Card::V6 => 6,
            Card::V7 => 7,
            Card::V8 => 8,
            Card::V9 => 9,
            Card::V10(_) => 10,
        }
    }

    /// Stable index in the 10-variant view (`0..=9`).
    ///
    /// `V10(_)` returns `8` regardless of `TenRank`. Used to index
    /// `Deck::to_array()` / `Deck::count()`. Tuple variants cannot be
    /// cast `as usize` directly; this method is the substitute.
    #[must_use]
    pub fn index(&self) -> usize {
        match self {
            Card::V2 => 0,
            Card::V3 => 1,
            Card::V4 => 2,
            Card::V5 => 3,
            Card::V6 => 4,
            Card::V7 => 5,
            Card::V8 => 6,
            Card::V9 => 7,
            Card::V10(_) => 8,
            Card::Ace => 9,
        }
    }

    /// Stable index in the 13-variant view (`0..=12`).
    ///
    /// `V10(TenRank::T/J/Q/K)` returns `8/9/10/11`; `Ace` returns `12`.
    /// Used by `Deck::to_array_fine()` and strict-mode pattern arrays.
    #[must_use]
    pub fn fine_index(&self) -> usize {
        match self {
            Card::V2 => 0,
            Card::V3 => 1,
            Card::V4 => 2,
            Card::V5 => 3,
            Card::V6 => 4,
            Card::V7 => 5,
            Card::V8 => 6,
            Card::V9 => 7,
            Card::V10(TenRank::T) => 8,
            Card::V10(TenRank::J) => 9,
            Card::V10(TenRank::Q) => 10,
            Card::V10(TenRank::K) => 11,
            Card::Ace => 12,
        }
    }

    /// 10-variant iterator (`V10(_)` represented by `V10(TenRank::T)`).
    ///
    /// Standard iterator used by code that relies on the `[_; 10]` array
    /// layout.
    #[must_use]
    pub fn iter() -> std::array::IntoIter<Card, 10> {
        [
            Card::V2,
            Card::V3,
            Card::V4,
            Card::V5,
            Card::V6,
            Card::V7,
            Card::V8,
            Card::V9,
            Card::V10(TenRank::T),
            Card::Ace,
        ]
        .into_iter()
    }

    /// 13-variant iterator (emits each `TenRank` of `V10` separately).
    ///
    /// Use only on code paths that need `TenRank` distinction, e.g.,
    /// strict-mode player pattern generation.
    #[must_use]
    pub fn iter_fine() -> std::array::IntoIter<Card, 13> {
        [
            Card::V2,
            Card::V3,
            Card::V4,
            Card::V5,
            Card::V6,
            Card::V7,
            Card::V8,
            Card::V9,
            Card::V10(TenRank::T),
            Card::V10(TenRank::J),
            Card::V10(TenRank::Q),
            Card::V10(TenRank::K),
            Card::Ace,
        ]
        .into_iter()
    }
}

/// `strum::IntoEnumIterator` impl so that
/// `use strum::IntoEnumIterator; Card::iter()` keeps working. Matches the
/// signature of the inherent `Card::iter()`.
impl IntoEnumIterator for Card {
    type Iterator = std::array::IntoIter<Card, 10>;

    fn iter() -> Self::Iterator {
        Card::iter()
    }
}

/// Card-string parse error.
///
/// ```
/// use blackjack_evaluator::Card;
///
/// let result: Result<Card, _> = "X".parse();
/// assert!(result.is_err());
/// let err = result.unwrap_err();
/// assert_eq!(err.invalid_value(), "X");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("invalid card string '{invalid_value}': expected A, 1-10, T, J, Q, K")]
pub struct ParseCardError {
    invalid_value: String,
}

impl ParseCardError {
    /// The invalid input that failed to parse.
    #[must_use]
    pub fn invalid_value(&self) -> &str {
        &self.invalid_value
    }
}

impl FromStr for Card {
    type Err = ParseCardError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "A" | "1" => Ok(Card::Ace),
            "2" => Ok(Card::V2),
            "3" => Ok(Card::V3),
            "4" => Ok(Card::V4),
            "5" => Ok(Card::V5),
            "6" => Ok(Card::V6),
            "7" => Ok(Card::V7),
            "8" => Ok(Card::V8),
            "9" => Ok(Card::V9),
            "10" | "V10" | "T" => Ok(Card::V10(TenRank::T)),
            "J" => Ok(Card::V10(TenRank::J)),
            "Q" => Ok(Card::V10(TenRank::Q)),
            "K" => Ok(Card::V10(TenRank::K)),
            _ => Err(ParseCardError {
                invalid_value: s.to_string(),
            }),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use rstest::rstest;

    mod value {
        use super::*;

        #[rstest]
        #[case::ace(Card::Ace, 11)]
        #[case::v2(Card::V2, 2)]
        #[case::v3(Card::V3, 3)]
        #[case::v4(Card::V4, 4)]
        #[case::v5(Card::V5, 5)]
        #[case::v6(Card::V6, 6)]
        #[case::v7(Card::V7, 7)]
        #[case::v8(Card::V8, 8)]
        #[case::v9(Card::V9, 9)]
        #[case::v10_t(Card::V10(TenRank::T), 10)]
        #[case::v10_j(Card::V10(TenRank::J), 10)]
        #[case::v10_q(Card::V10(TenRank::Q), 10)]
        #[case::v10_k(Card::V10(TenRank::K), 10)]
        fn test_value(#[case] card: Card, #[case] expected: usize) {
            assert_eq!(card.value(), expected);
        }
    }

    mod ord {
        use super::*;

        #[rstest]
        #[case::v2_lt_v3(Card::V2, Card::V3)]
        #[case::v9_lt_v10(Card::V9, Card::V10(TenRank::T))]
        #[case::v10_lt_ace(Card::V10(TenRank::K), Card::Ace)]
        fn test_ordering(#[case] smaller: Card, #[case] larger: Card) {
            assert!(smaller < larger);
        }

        #[test]
        fn test_v10_subrank_ordering() {
            assert!(Card::V10(TenRank::T) < Card::V10(TenRank::J));
            assert!(Card::V10(TenRank::J) < Card::V10(TenRank::Q));
            assert!(Card::V10(TenRank::Q) < Card::V10(TenRank::K));
        }

        #[test]
        fn test_equal() {
            assert_eq!(
                Card::V10(TenRank::T).cmp(&Card::V10(TenRank::T)),
                std::cmp::Ordering::Equal
            );
        }
    }

    mod parse {
        use super::*;

        #[rstest]
        #[case::a("A", Card::Ace)]
        #[case::one("1", Card::Ace)]
        #[case::two("2", Card::V2)]
        #[case::three("3", Card::V3)]
        #[case::four("4", Card::V4)]
        #[case::five("5", Card::V5)]
        #[case::six("6", Card::V6)]
        #[case::seven("7", Card::V7)]
        #[case::eight("8", Card::V8)]
        #[case::nine("9", Card::V9)]
        #[case::ten("10", Card::V10(TenRank::T))]
        #[case::t("T", Card::V10(TenRank::T))]
        #[case::j("J", Card::V10(TenRank::J))]
        #[case::q("Q", Card::V10(TenRank::Q))]
        #[case::k("K", Card::V10(TenRank::K))]
        #[case::v10("V10", Card::V10(TenRank::T))]
        fn test_from_str(#[case] input: &str, #[case] expected: Card) {
            assert_eq!(input.parse::<Card>().unwrap(), expected);
        }

        #[rstest]
        #[case::x("X")]
        #[case::empty("")]
        #[case::eleven("11")]
        fn test_parse_error(#[case] input: &str) {
            let err = input.parse::<Card>().unwrap_err();
            assert_eq!(err.invalid_value(), input);
        }
    }

    mod iter {
        use super::*;

        #[test]
        fn test_count() {
            assert_eq!(Card::iter().count(), 10);
        }

        #[test]
        fn test_count_fine() {
            assert_eq!(Card::iter_fine().count(), 13);
        }

        #[test]
        fn test_order() {
            let all: Vec<Card> = Card::iter().collect();
            assert_eq!(all[0], Card::V2);
            assert_eq!(all[8], Card::V10(TenRank::T));
            assert_eq!(all[9], Card::Ace);
        }

        #[test]
        fn test_order_fine() {
            let all: Vec<Card> = Card::iter_fine().collect();
            assert_eq!(all[0], Card::V2);
            assert_eq!(all[8], Card::V10(TenRank::T));
            assert_eq!(all[9], Card::V10(TenRank::J));
            assert_eq!(all[10], Card::V10(TenRank::Q));
            assert_eq!(all[11], Card::V10(TenRank::K));
            assert_eq!(all[12], Card::Ace);
        }

        #[test]
        fn test_index_roundtrip() {
            for (i, card) in Card::iter().enumerate() {
                assert_eq!(card.index(), i);
            }
        }

        #[test]
        fn test_v10_index_is_8_for_all_tenranks() {
            for tr in TenRank::iter() {
                assert_eq!(Card::V10(tr).index(), 8);
            }
        }
    }

    mod ten_rank {
        use super::*;

        #[test]
        fn test_iter_count() {
            assert_eq!(TenRank::iter().count(), 4);
        }

        #[rstest]
        #[case::t("T", TenRank::T)]
        #[case::j("J", TenRank::J)]
        #[case::q("Q", TenRank::Q)]
        #[case::k("K", TenRank::K)]
        #[case::ten("10", TenRank::T)]
        #[case::v10("V10", TenRank::T)]
        fn test_from_str(#[case] input: &str, #[case] expected: TenRank) {
            assert_eq!(input.parse::<TenRank>().unwrap(), expected);
        }
    }
}
