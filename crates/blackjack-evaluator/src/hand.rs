// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 kyohah

//! Hand **evaluation state** types.
//!
//! ## Type roles
//!
//! | Type | Meaning |
//! |---|---|
//! | [`Deck`] | Per-rank card counts (general-purpose container for shoes, hands, draw patterns) |
//! | [`HandState`] | Categorical evaluation derived from cards (`Soft` / `Hard` / `Pair` / `BlackJack` / `Burst`) |
//! | [`HandScore`] | Numeric hand result (`Value(4..21)` / `BlackJack` / `Burst`) |
//!
//! EV computation does not keep the exact card sequence; the current
//! situation is captured by `HandState` alone. For example `[V7, V8]` and
//! `[V5, V10]` both collapse to `HandState::Hard(HandScore::Value(15))`,
//! sharing the same cache entry.
//!
//! Convert from cards to `HandState` via [`HandState::from_cards`] or
//! [`From<Deck>`](HandState::from).

use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::ops::Add;

use crate::{Card, Deck, TenRank};

/// Numeric hand result.
///
/// In blackjack the result is either a value (4..=21), a blackjack
/// (21 on 2 cards: Ace + 10-value), or a bust (22+).
///
/// [`HandState`] carries the categorical classification (Soft / Hard /
/// Pair), and the inner `Soft(HandScore)` / `Hard(HandScore)` carries
/// this concrete numeric result.
#[derive(Clone, Debug, Deserialize, Serialize, Hash, PartialEq, Eq)]
pub enum HandScore {
    /// Blackjack (21 on the initial two cards = Ace + 10-value).
    BlackJack,
    /// Numeric total (4..=21).
    Value(usize),
    /// Bust (22+, automatic loss).
    Burst,
}

impl HandScore {
    /// Whether this score is a blackjack.
    #[must_use]
    pub fn is_blackjack(&self) -> bool {
        matches!(self, HandScore::BlackJack)
    }

    /// Whether this score is a bust.
    #[must_use]
    pub fn is_burst(&self) -> bool {
        matches!(self, HandScore::Burst)
    }
}

impl PartialOrd for HandScore {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for HandScore {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (HandScore::BlackJack, HandScore::BlackJack) | (HandScore::Burst, HandScore::Burst) => {
                Ordering::Equal
            }
            (HandScore::BlackJack, _) => Ordering::Greater,
            (_, HandScore::BlackJack) => Ordering::Less,
            (HandScore::Burst, _) => Ordering::Greater,
            (_, HandScore::Burst) => Ordering::Less,
            (HandScore::Value(v1), HandScore::Value(v2)) => v1.cmp(v2),
        }
    }
}

/// Categorical evaluation state of a player or dealer hand.
///
/// Holds the categorical classification needed for blackjack strategy
/// decisions (`Soft` / `Hard` / `Pair` / `BlackJack` / `Burst`) rather
/// than the exact card sequence. For per-rank composition use
/// [`Deck`].
///
/// Example: `[V7, V8]` and `[V5, V10]` both collapse to
/// `HandState::Hard(HandScore::Value(15))`, so EV computation can share
/// the same cache entry — a major search-cost reduction.
///
/// # Variant meanings
///
/// - **Soft**: Ace counted as 11 (e.g. A+6 = 17). On bust risk the Ace
///   can be demoted to 1 for recomputation.
/// - **Hard**: Hand has no Ace, or the Ace is counted as 1. Higher bust
///   risk.
/// - **Pair**: Two equal-rank cards (splittable). Carries one `Card`.
/// - **None**: Empty hand (initial state).
#[derive(Clone, Debug, Deserialize, Serialize, Hash, PartialEq, Eq)]
pub enum HandState {
    /// Soft hand (Ace counted as 11).
    Soft(HandScore),
    /// Hard hand (no Ace, or Ace counted as 1).
    Hard(HandScore),
    /// Pair (two splittable identical cards).
    Pair(Card),
    /// No cards yet (initial state).
    None,
}

impl HandState {
    /// Whether this hand is bust.
    #[must_use]
    pub fn is_burst(&self) -> bool {
        matches!(self, HandState::Hard(HandScore::Burst))
    }

    /// Whether this hand is a blackjack.
    #[must_use]
    pub fn is_blackjack(&self) -> bool {
        matches!(self, HandState::Soft(HandScore::BlackJack))
    }

    /// Whether this hand totals 21.
    #[must_use]
    pub fn is_21(&self) -> bool {
        matches!(
            self,
            HandState::Hard(HandScore::Value(21)) | HandState::Soft(HandScore::Value(21))
        )
    }

    /// Whether the total is ≤ 11 (excludes pairs).
    #[must_use]
    pub fn is_lteq_11(&self) -> bool {
        match self {
            HandState::Hard(HandScore::Value(v)) | HandState::Soft(HandScore::Value(v)) => *v <= 11,
            _ => false,
        }
    }

    /// Whether this hand is a pair.
    #[must_use]
    pub fn is_pair(&self) -> bool {
        matches!(self, HandState::Pair(_))
    }

    /// Demote `Soft(BlackJack)` to `Soft(Value(21))`; leave other states
    /// unchanged.
    ///
    /// Post-split 21 is not paid as a blackjack under the world-standard
    /// rule (treated as ordinary 21). Use this when constructing split
    /// sub-hands or rendering a hand that has already been split.
    ///
    /// # Examples
    ///
    /// ```
    /// # use blackjack_evaluator::{HandScore, HandState};
    /// assert_eq!(
    ///     HandState::Soft(HandScore::BlackJack).demote_bj_to_21(),
    ///     HandState::Soft(HandScore::Value(21)),
    /// );
    /// // Non-BJ states are unchanged.
    /// let hard17 = HandState::Hard(HandScore::Value(17));
    /// assert_eq!(hard17.clone().demote_bj_to_21(), hard17);
    /// ```
    #[must_use]
    pub fn demote_bj_to_21(self) -> HandState {
        match self {
            HandState::Soft(HandScore::BlackJack) => HandState::Soft(HandScore::Value(21)),
            other => other,
        }
    }

    /// Flatten `Pair` into the equivalent `Hard` / `Soft` representation;
    /// leave non-pairs unchanged.
    ///
    /// Used in contexts where splits are no longer possible (e.g. after
    /// the `max_splits` cap is reached) to determine how the hand should
    /// be played. Leaving it as `Pair` would suggest "still splittable"
    /// to the UI / strategy layer. Flattening rules:
    ///
    /// - `Pair(Ace)` → `Soft(Value(12))` (soft 12 = 11 + 1)
    /// - `Pair(other)` → `Hard(Value(2 * value))` (e.g. Pair(V5) → Hard(10))
    /// - Non-`Pair` → returned unchanged
    ///
    /// # Examples
    ///
    /// ```
    /// # use blackjack_evaluator::{Card, HandState, HandScore};
    /// assert_eq!(
    ///     HandState::Pair(Card::V5).flatten_pair(),
    ///     HandState::Hard(HandScore::Value(10)),
    /// );
    /// assert_eq!(
    ///     HandState::Pair(Card::Ace).flatten_pair(),
    ///     HandState::Soft(HandScore::Value(12)),
    /// );
    /// // Non-pair states are unchanged.
    /// let soft17 = HandState::Soft(HandScore::Value(17));
    /// assert_eq!(soft17.clone().flatten_pair(), soft17);
    /// ```
    #[must_use]
    pub fn flatten_pair(self) -> HandState {
        match self {
            HandState::Pair(Card::Ace) => HandState::Soft(HandScore::Value(12)),
            HandState::Pair(c) => HandState::Hard(HandScore::Value(c.value() * 2)),
            other => other,
        }
    }

    /// Build a `HandState` from a card slice (default behavior).
    ///
    /// Card order does not matter — the total and Ace demotion fully
    /// determine the state. Convenient for test code that writes the
    /// hand inline.
    ///
    /// **V10 pair handling**: pairs of 10-value cards (T / J / Q / K)
    /// are classified as `Pair(Card::V10(TenRank::T))` (representative
    /// rank) regardless of the actual `TenRank` combination. For example
    /// `[V10(T), V10(J)]` is a `Pair` — matching the long-standing
    /// industry default. For strict same-rank pair detection use
    /// [`HandState::from_cards_strict`].
    ///
    /// # Examples
    ///
    /// ```
    /// # use blackjack_evaluator::{Card, HandState, HandScore};
    /// let hand = HandState::from_cards(&[Card::V8, Card::V8]);
    /// assert!(hand.is_pair());
    /// ```
    #[must_use]
    pub fn from_cards(cards: &[Card]) -> Self {
        HandState::from(Deck::from_cards(cards))
    }

    /// Build a `HandState` from a card slice in strict mode.
    ///
    /// Difference from the default [`HandState::from_cards`] is in the
    /// **10-value pair classification**:
    /// - Default: `[V10(T), V10(J)]` → `Pair(V10(T))`
    /// - Strict: `[V10(T), V10(J)]` → `Hard(Value(20))`;
    ///   only `[V10(T), V10(T)]` etc. become `Pair`.
    ///
    /// Used for pattern generation under the same-rank-only split rule
    /// (`Rule::strict_ten_pairs = true`). Two 10-value cards of
    /// different `TenRank` are not a pair and cannot be split.
    #[must_use]
    pub fn from_cards_strict(cards: &[Card]) -> Self {
        HandState::from_deck_strict(&Deck::from_cards(cards))
    }

    /// Strict-mode variant of `From<Deck>`. Treats only same-rank pairs
    /// of 10-value cards as `Pair`.
    #[must_use]
    pub fn from_deck_strict(deck: &Deck) -> Self {
        hand_state_from_deck(deck, true)
    }

    /// Append one card (in-place mutation).
    ///
    /// # Hard + Ace handling
    ///
    /// If the current total `v` is ≤ 10, the Ace can count as 11 without
    /// busting, so the result becomes **`Soft(v + 11)`** (the Ace can
    /// still be demoted to 1 later if a hit would otherwise bust). If
    /// `v >= 11`, counting the Ace as 11 would bust, so it's taken as 1
    /// and the hand stays `Hard(v + 1)`.
    ///
    /// Examples:
    /// - `Hard(5) + Ace` → `Soft(16)` (e.g. `[V2, V3]` + `Ace` → 5+11=16;
    ///   a subsequent bust-causing hit can demote the Ace and return to
    ///   `Hard(6+X)`).
    /// - `Hard(10) + Ace` → `Soft(21)` (e.g. `[V4, V6]` + `Ace` → 10+11=21).
    /// - `Hard(11) + Ace` → `Hard(12)` (11+11=22 busts, so Ace=1; 11+1=12).
    /// - `Hard(20) + Ace` → `Hard(21)` (20+11=31 busts, so Ace=1; 20+1=21).
    ///
    /// # Panics
    ///
    /// Panics when called on an invalid state (post-bust or
    /// post-blackjack).
    pub fn push(&mut self, card: Card) {
        *self = match self {
            HandState::Hard(HandScore::Value(v)) => {
                if card == Card::Ace {
                    // If counting the Ace as 11 doesn't bust, become Soft;
                    // otherwise stay Hard with Ace=1.
                    if *v + 11 <= 21 {
                        HandState::Soft(HandScore::Value(*v + 11))
                    } else {
                        let new_value = *v + 1;
                        if new_value > 21 {
                            HandState::Hard(HandScore::Burst)
                        } else {
                            HandState::Hard(HandScore::Value(new_value))
                        }
                    }
                } else {
                    let new_value = *v + card.value();
                    if new_value > 21 {
                        HandState::Hard(HandScore::Burst)
                    } else {
                        HandState::Hard(HandScore::Value(new_value))
                    }
                }
            }
            // 20(A, 9) + A → 21 hard
            // 20(A, 9) + 2 → 12 hard
            // 20(A, 9) + 10 → 20 hard
            // 12(A, 2) + A → 13 soft
            // 12(A, 2) + 2 → 14 soft
            // 12(A, 2) + 10 → 13 hard
            HandState::Soft(HandScore::Value(v)) => {
                // In a soft hand the existing Ace is already counted as 11,
                // so a new Ace is counted as 1.
                let add_value: usize = if card == Card::Ace { 1 } else { card.value() };
                let new_value = *v + add_value;
                if new_value > 21 {
                    let new_value = new_value - 10;
                    HandState::Hard(HandScore::Value(new_value))
                } else {
                    HandState::Soft(HandScore::Value(new_value))
                }
            }
            HandState::Pair(c) => {
                // Evaluate `[c, c, card]` directly — hot path; faster than
                // routing through `HandState::from_cards`.
                //
                // We can exploit known structure:
                // - Always exactly 3 cards → no `total_cards == 0/1/2` branch
                // - 3 cards → no need to check for `BlackJack` (2-card 21)
                // - Ace count is known up front (2 if `c == Ace`, +1 if
                //   `card == Ace`)
                let aces = (if *c == Card::Ace { 2 } else { 0 })
                    + usize::from(card == Card::Ace);
                // Sum all Aces as 11 (`Card::Ace.value()` returns 11).
                let mut total = 2 * c.value() + card.value();
                let mut aces_remaining = aces;
                while total > 21 && aces_remaining > 0 {
                    total -= 10;
                    aces_remaining -= 1;
                }
                if total > 21 {
                    HandState::Hard(HandScore::Burst)
                } else if aces_remaining > 0 {
                    HandState::Soft(HandScore::Value(total))
                } else {
                    HandState::Hard(HandScore::Value(total))
                }
            }
            HandState::None => {
                // First card: Ace → Soft(11), otherwise Hard(value).
                if card == Card::Ace {
                    HandState::Soft(HandScore::Value(11))
                } else {
                    HandState::Hard(HandScore::Value(card.value()))
                }
            }
            _ => panic!("cannot push onto invalid HandState self: {self:?} card {card:?}"),
        };
    }

    /// Pack a `HandState` into a single byte.
    ///
    /// Common encoding used by cache keys (`CompactKey` etc.) in
    /// downstream solvers. The byte layout is defined here in exactly
    /// one place.
    ///
    /// # Encoding
    ///
    /// - `bits[7:6]` = tag (`00` = Soft, `01` = Hard, `10` = Pair, `11` = None)
    /// - `bits[5:0]` = payload
    ///   - Soft / Hard: `Value(v)` → `v` (0..=21), `Burst` → 22,
    ///     `BlackJack` → 23
    ///   - Pair: `(card.fine_index() & 0x0F) << 2`
    ///   - None: 0
    ///
    /// # Examples
    ///
    /// ```
    /// # use blackjack_evaluator::{HandScore, HandState};
    /// // Same HandState always packs to the same byte.
    /// assert_eq!(
    ///     HandState::Hard(HandScore::Value(15)).pack(),
    ///     HandState::Hard(HandScore::Value(15)).pack(),
    /// );
    /// ```
    #[must_use]
    #[allow(clippy::cast_possible_truncation)]
    pub fn pack(&self) -> u8 {
        fn pack_score(s: &HandScore) -> u8 {
            match s {
                HandScore::Value(v) => (*v as u8) & 0x3F,
                HandScore::Burst => 22,
                HandScore::BlackJack => 23,
            }
        }
        match self {
            HandState::Soft(s) => pack_score(s),
            HandState::Hard(s) => (0b01 << 6) | pack_score(s),
            HandState::Pair(card) => (0b10 << 6) | ((card.fine_index() as u8 & 0x0F) << 2),
            HandState::None => 0b11 << 6,
        }
    }
}

/// `HandState + Card` returns a new `HandState` with the card added.
impl Add<Card> for HandState {
    type Output = Self;

    fn add(mut self, card: Card) -> Self::Output {
        self.push(card);
        self
    }
}

/// `&HandState + Card` returns a new `HandState` with the card added.
impl Add<Card> for &HandState {
    type Output = HandState;

    fn add(self, card: Card) -> Self::Output {
        let mut new_hand = self.clone();
        new_hand.push(card);
        new_hand
    }
}

impl PartialOrd for HandState {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for HandState {
    fn cmp(&self, other: &Self) -> Ordering {
        // Hard > Soft > Pair > None
        match (self, other) {
            (HandState::Hard(h1), HandState::Hard(h2)) | (HandState::Soft(h1), HandState::Soft(h2)) => h1.cmp(h2),
            (HandState::Soft(_), HandState::Hard(_)) => Ordering::Less,
            (HandState::Hard(_) | HandState::Soft(_), _) => Ordering::Greater,
            (HandState::Pair(c1), HandState::Pair(c2)) => c1.cmp(c2),
            (HandState::None, HandState::None) => Ordering::Equal,
            (HandState::Pair(_) | HandState::None, _) => Ordering::Less,
        }
    }
}

/// 2-byte packed `HandState` for cache keys.
///
/// `Hash` and `PartialEq` semantics match `HandState` (same `HandState`
/// → same `HandStateKey`). `Ord` is designed to match `HandState::cmp`
/// where possible.
///
/// # Encoding
///
/// Upper 4 bits = variant tag (None=0 / Pair=1 / Soft=2 / Hard=3);
/// lower 12 bits = payload:
/// - `None`: 0
/// - `Pair(Card)`: card encoded as 0..=12 in `Card::cmp` order
/// - `Soft(score)` / `Hard(score)`: score encoded as
///   `Value(v) = v` (≤ 999), `Burst = 1000`, `BlackJack = 1001` (matches
///   `HandScore::cmp` ordering)
///
/// Tag ordering (None < Pair < Soft < Hard) aligns with `HandState::cmp`
/// (Hard > Soft > Pair > None), and within the same tag the payload
/// gives a correct order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HandStateKey(u16);

impl HandStateKey {
    const TAG_SHIFT: u16 = 12;
    const PAYLOAD_MASK: u16 = (1 << Self::TAG_SHIFT) - 1;
    const TAG_NONE: u16 = 0;
    const TAG_PAIR: u16 = 1;
    const TAG_SOFT: u16 = 2;
    const TAG_HARD: u16 = 3;

    const SCORE_BURST: u16 = 1000;
    const SCORE_BJ: u16 = 1001;

    /// Convert a `HandState` into a `HandStateKey`.
    ///
    /// # Panics
    ///
    /// Panics on `HandScore::Value(v)` with `v >= 1000`. Cannot occur in
    /// the practical value range (`v ≤ 21`).
    #[must_use]
    pub fn from_state(s: &HandState) -> Self {
        let packed = match s {
            HandState::None => Self::TAG_NONE << Self::TAG_SHIFT,
            HandState::Pair(c) => {
                (Self::TAG_PAIR << Self::TAG_SHIFT) | Self::encode_card(*c)
            }
            HandState::Soft(sc) => {
                (Self::TAG_SOFT << Self::TAG_SHIFT) | Self::encode_score(sc)
            }
            HandState::Hard(sc) => {
                (Self::TAG_HARD << Self::TAG_SHIFT) | Self::encode_score(sc)
            }
        };
        Self(packed)
    }

    fn encode_card(c: Card) -> u16 {
        match c {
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

    fn encode_score(s: &HandScore) -> u16 {
        match s {
            HandScore::Value(v) => {
                let v_u16 = u16::try_from(*v).expect("score value fits in u16");
                assert!(v_u16 < Self::SCORE_BURST, "HandScore::Value({v}) out of range");
                v_u16
            }
            HandScore::Burst => Self::SCORE_BURST,
            HandScore::BlackJack => Self::SCORE_BJ,
        }
    }

    /// Raw u16 encoding (test / debug use).
    #[must_use]
    pub fn as_u16(self) -> u16 {
        self.0
    }

    /// Payload bits only (test use).
    #[must_use]
    pub fn payload(self) -> u16 {
        self.0 & Self::PAYLOAD_MASK
    }
}

impl From<&HandState> for HandStateKey {
    fn from(s: &HandState) -> Self {
        Self::from_state(s)
    }
}

impl From<Deck> for HandState {
    /// Build a `HandState` from a per-rank `Deck` count (default behavior).
    ///
    /// `Deck` is unordered, so this conversion derives state from the
    /// total and Ace demotion only. As a result `[V5, V6]` and
    /// `[V4, V7]` both collapse to `Hard(Value(11))`.
    ///
    /// Only an Ace + 10-value pair across exactly 2 cards becomes
    /// `BlackJack`. Other 2-card hands are `Pair` (same rank) or
    /// `Hard` / `Soft` (different rank).
    ///
    /// **V10 pair handling (default)**: a mixed `TenRank` pair such as
    /// `[V10(T), V10(J)]` is also classified as `Pair(V10(TenRank::T))`
    /// (representative rank) — the long-standing industry default. For
    /// strict same-rank pair detection use [`HandState::from_deck_strict`].
    fn from(deck: Deck) -> Self {
        hand_state_from_deck(&deck, false)
    }
}

/// Core implementation of `Deck` → `HandState` conversion.
///
/// When `strict` is `true`, 10-value pairs become `Pair` only when both
/// cards share the same `TenRank`; mixed pairs (e.g. `[V10(T), V10(J)]`)
/// fall through to `Hard(Value(20))`. When `false` (default), any two
/// 10-value cards count as `Pair(V10(T))` (representative).
fn hand_state_from_deck(deck: &Deck, strict: bool) -> HandState {
    let total_cards = deck.len();
    if total_cards == 0 {
        return HandState::None;
    }
    if total_cards == 1 {
        // 10-variant check: find the rank with count 1 and return the
        // representative.
        for card in [
            Card::V2,
            Card::V3,
            Card::V4,
            Card::V5,
            Card::V6,
            Card::V7,
            Card::V8,
            Card::V9,
            Card::Ace,
        ] {
            if deck.count(card) == 1 {
                return if card == Card::Ace {
                    HandState::Soft(HandScore::Value(11))
                } else {
                    HandState::Hard(HandScore::Value(card.value()))
                };
            }
        }
        // One V10 card (TenRank irrelevant — Hard(10) for either).
        if deck.v10_total() == 1 {
            return HandState::Hard(HandScore::Value(10));
        }
        unreachable!("total_cards == 1 but no card with count 1")
    }
    // 2-card pair detection.
    if total_cards == 2 {
        // Non-10-value pair (default behavior).
        for card in [
            Card::V2,
            Card::V3,
            Card::V4,
            Card::V5,
            Card::V6,
            Card::V7,
            Card::V8,
            Card::V9,
            Card::Ace,
        ] {
            if deck.count(card) == 2 {
                return HandState::Pair(card);
            }
        }
        // 10-value pair: strict → same `TenRank` only; default →
        // aggregate-of-two counts as Pair.
        if strict {
            for rank in [TenRank::T, TenRank::J, TenRank::Q, TenRank::K] {
                if deck.v10_of(rank) == 2 {
                    return HandState::Pair(Card::V10(rank));
                }
            }
            // Mixed V10 pairs fall through to Hard(20) below.
        } else if deck.v10_total() == 2 {
            // Default: mixed-TenRank pair still counts as Pair;
            // representative is T.
            return HandState::Pair(Card::V10(TenRank::T));
        }
    }
    // Total + Ace demotion to determine the state.
    let mut total = 0usize;
    let mut aces = deck.count(Card::Ace);
    // Sum Aces as 11; other cards at face value.
    total += deck.count(Card::V2) * 2;
    total += deck.count(Card::V3) * 3;
    total += deck.count(Card::V4) * 4;
    total += deck.count(Card::V5) * 5;
    total += deck.count(Card::V6) * 6;
    total += deck.count(Card::V7) * 7;
    total += deck.count(Card::V8) * 8;
    total += deck.count(Card::V9) * 9;
    total += deck.v10_total() * 10;
    total += aces * 11;
    // Demote Aces to 1 when over 21.
    while total > 21 && aces > 0 {
        total -= 10;
        aces -= 1;
    }
    if total == 21 && total_cards == 2 {
        HandState::Soft(HandScore::BlackJack)
    } else if aces > 0 {
        HandState::Soft(HandScore::Value(total))
    } else if total > 21 {
        HandState::Hard(HandScore::Burst)
    } else {
        HandState::Hard(HandScore::Value(total))
    }
}

impl From<&HandState> for HandScore {
    /// Derive the numeric hand result from a `HandState`.
    ///
    /// # `Pair(Ace)` handling
    ///
    /// `From::from(&Pair(Ace)) = Value(12)`. Strictly speaking, `[A, A]`
    /// is **Soft 12** (one Ace as 11, the other as 1), but this return
    /// value is only used for **magnitude comparison** against dealer
    /// totals in `stand_ev` etc., where the Hard / Soft distinction does
    /// not affect the outcome (both compare as `12 < 17` and lose).
    ///
    /// When `push(card)` is invoked on `Pair(Ace)`, the path through
    /// `HandState::from_cards` converts it to the correct `Soft(n)`, so
    /// post-hit state remains consistent.
    ///
    /// # Panics
    ///
    /// Should be unreachable for invalid combinations such as
    /// `HandState::Hard(HandScore::BlackJack)`; panics if hit anyway.
    fn from(hand: &HandState) -> Self {
        match hand {
            HandState::Hard(HandScore::Value(v)) | HandState::Soft(HandScore::Value(v)) => {
                HandScore::Value(*v)
            }
            HandState::Soft(HandScore::BlackJack) => HandScore::BlackJack,
            HandState::Hard(HandScore::Burst) => HandScore::Burst,
            HandState::Pair(c) => {
                if c == &Card::Ace {
                    // Pair(Ace) = [A, A] is semantically Soft 12, but
                    // only the value matters for stand_ev comparison.
                    HandScore::Value(12)
                } else {
                    HandScore::Value(c.value() * 2)
                }
            }
            HandState::None => HandScore::Value(0),
            _ => panic!("Invalid hand"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    mod from_cards {
        use super::*;

        #[test]
        fn test_hard_hand() {
            let hand: HandState = HandState::from_cards(&[Card::V2, Card::V3, Card::V10(TenRank::T)]);
            assert_eq!(hand, HandState::Hard(HandScore::Value(15)));
        }

        #[test]
        fn test_soft_hand() {
            let hand: HandState = HandState::from_cards(&[Card::Ace, Card::V9]);
            assert_eq!(hand, HandState::Soft(HandScore::Value(20)));
        }

        #[test]
        fn test_blackjack() {
            let hand: HandState = HandState::from_cards(&[Card::Ace, Card::V10(TenRank::T)]);
            assert_eq!(hand, HandState::Soft(HandScore::BlackJack));
        }

        #[test]
        fn test_pair() {
            let hand: HandState = HandState::from_cards(&[Card::V8, Card::V8]);
            assert_eq!(hand, HandState::Pair(Card::V8));
        }

        #[test]
        fn test_burst() {
            let hand: HandState = HandState::from_cards(&[Card::V10(TenRank::T), Card::V10(TenRank::T), Card::V7]);
            assert_eq!(hand, HandState::Hard(HandScore::Burst));
        }

        #[test]
        fn test_empty() {
            let hand: HandState = HandState::from_cards(&[]);
            assert_eq!(hand, HandState::None);
        }

        #[test]
        fn test_single_ace() {
            let hand: HandState = HandState::from_cards(&[Card::Ace]);
            assert_eq!(hand, HandState::Soft(HandScore::Value(11)));
        }

        #[test]
        fn test_single_non_ace() {
            let hand: HandState = HandState::from_cards(&[Card::V5]);
            assert_eq!(hand, HandState::Hard(HandScore::Value(5)));
        }

        #[test]
        fn test_v10_mixed_pair_default() {
            // Default: TJ is treated as Pair(V10(T)) (historical behavior).
            let hand = HandState::from_cards(&[Card::V10(TenRank::T), Card::V10(TenRank::J)]);
            assert_eq!(hand, HandState::Pair(Card::V10(TenRank::T)));
        }

        #[test]
        fn test_v10_same_rank_pair_default() {
            // Default: TT is Pair(V10(T)) (naturally Pair).
            let hand = HandState::from_cards(&[Card::V10(TenRank::J), Card::V10(TenRank::J)]);
            assert_eq!(hand, HandState::Pair(Card::V10(TenRank::T)));
        }
    }

    mod from_cards_strict {
        use super::*;

        #[test]
        fn test_same_rank_is_pair() {
            let hand =
                HandState::from_cards_strict(&[Card::V10(TenRank::T), Card::V10(TenRank::T)]);
            assert_eq!(hand, HandState::Pair(Card::V10(TenRank::T)));
        }

        #[test]
        fn test_same_rank_j_is_pair() {
            let hand =
                HandState::from_cards_strict(&[Card::V10(TenRank::J), Card::V10(TenRank::J)]);
            assert_eq!(hand, HandState::Pair(Card::V10(TenRank::J)));
        }

        #[test]
        fn test_mixed_tj_is_hard_20() {
            let hand =
                HandState::from_cards_strict(&[Card::V10(TenRank::T), Card::V10(TenRank::J)]);
            assert_eq!(hand, HandState::Hard(HandScore::Value(20)));
        }

        #[test]
        fn test_mixed_jk_is_hard_20() {
            let hand =
                HandState::from_cards_strict(&[Card::V10(TenRank::J), Card::V10(TenRank::K)]);
            assert_eq!(hand, HandState::Hard(HandScore::Value(20)));
        }

        #[test]
        fn test_non_ten_pair_unaffected() {
            let hand = HandState::from_cards_strict(&[Card::V8, Card::V8]);
            assert_eq!(hand, HandState::Pair(Card::V8));
        }

        #[test]
        fn test_blackjack_still_detected() {
            let hand = HandState::from_cards_strict(&[Card::Ace, Card::V10(TenRank::K)]);
            assert_eq!(hand, HandState::Soft(HandScore::BlackJack));
        }
    }

    mod predicates {
        use super::*;

        #[rstest]
        #[case::blackjack(HandState::Soft(HandScore::BlackJack), true)]
        #[case::soft_21(HandState::Soft(HandScore::Value(21)), false)]
        #[case::hard_20(HandState::Hard(HandScore::Value(20)), false)]
        fn test_is_blackjack(#[case] hand: HandState, #[case] expected: bool) {
            assert_eq!(hand.is_blackjack(), expected);
        }

        #[rstest]
        #[case::burst(HandState::Hard(HandScore::Burst), true)]
        #[case::hard_21(HandState::Hard(HandScore::Value(21)), false)]
        fn test_is_burst(#[case] hand: HandState, #[case] expected: bool) {
            assert_eq!(hand.is_burst(), expected);
        }

        #[rstest]
        #[case::hard_21(HandState::Hard(HandScore::Value(21)), true)]
        #[case::soft_21(HandState::Soft(HandScore::Value(21)), true)]
        #[case::hard_20(HandState::Hard(HandScore::Value(20)), false)]
        #[case::blackjack(HandState::Soft(HandScore::BlackJack), false)]
        fn test_is_21(#[case] hand: HandState, #[case] expected: bool) {
            assert_eq!(hand.is_21(), expected);
        }

        #[test]
        fn test_is_pair() {
            assert!(HandState::Pair(Card::V8).is_pair());
            assert!(!HandState::Hard(HandScore::Value(16)).is_pair());
        }

        #[rstest]
        #[case::hard_11(HandState::Hard(HandScore::Value(11)), true)]
        #[case::hard_12(HandState::Hard(HandScore::Value(12)), false)]
        #[case::soft_11(HandState::Soft(HandScore::Value(11)), true)]
        fn test_is_lteq_11(#[case] hand: HandState, #[case] expected: bool) {
            assert_eq!(hand.is_lteq_11(), expected);
        }

        #[rstest]
        #[case::bj_to_21(
            HandState::Soft(HandScore::BlackJack),
            HandState::Soft(HandScore::Value(21))
        )]
        #[case::soft_21_unchanged(
            HandState::Soft(HandScore::Value(21)),
            HandState::Soft(HandScore::Value(21))
        )]
        #[case::hard_15_unchanged(
            HandState::Hard(HandScore::Value(15)),
            HandState::Hard(HandScore::Value(15))
        )]
        #[case::pair_unchanged(
            HandState::Pair(Card::V8),
            HandState::Pair(Card::V8)
        )]
        #[case::none_unchanged(HandState::None, HandState::None)]
        fn test_demote_bj_to_21(#[case] hand: HandState, #[case] expected: HandState) {
            assert_eq!(hand.demote_bj_to_21(), expected);
        }

        #[rstest]
        #[case::pair_5(HandState::Pair(Card::V5), HandState::Hard(HandScore::Value(10)))]
        #[case::pair_8(HandState::Pair(Card::V8), HandState::Hard(HandScore::Value(16)))]
        #[case::pair_10(HandState::Pair(Card::V10(crate::TenRank::T)), HandState::Hard(HandScore::Value(20)))]
        #[case::pair_ace(HandState::Pair(Card::Ace), HandState::Soft(HandScore::Value(12)))]
        #[case::soft_17_unchanged(
            HandState::Soft(HandScore::Value(17)),
            HandState::Soft(HandScore::Value(17))
        )]
        #[case::hard_15_unchanged(
            HandState::Hard(HandScore::Value(15)),
            HandState::Hard(HandScore::Value(15))
        )]
        #[case::blackjack_unchanged(
            HandState::Soft(HandScore::BlackJack),
            HandState::Soft(HandScore::BlackJack)
        )]
        #[case::none_unchanged(HandState::None, HandState::None)]
        fn test_flatten_pair(#[case] hand: HandState, #[case] expected: HandState) {
            assert_eq!(hand.flatten_pair(), expected);
        }
    }

    mod from_hand_state_for_hand_score {
        use super::*;

        #[rstest]
        #[case::hard_15(HandState::Hard(HandScore::Value(15)), HandScore::Value(15))]
        #[case::soft_20(HandState::Soft(HandScore::Value(20)), HandScore::Value(20))]
        #[case::blackjack(HandState::Soft(HandScore::BlackJack), HandScore::BlackJack)]
        #[case::burst(HandState::Hard(HandScore::Burst), HandScore::Burst)]
        #[case::pair_8(HandState::Pair(Card::V8), HandScore::Value(16))]
        #[case::pair_ace(HandState::Pair(Card::Ace), HandScore::Value(12))]
        #[case::none(HandState::None, HandScore::Value(0))]
        fn test_score(#[case] hand: HandState, #[case] expected: HandScore) {
            assert_eq!(HandScore::from(&hand), expected);
        }
    }

    mod push {
        use super::*;

        #[test]
        fn test_hard_plus_ace_no_soft() {
            // Hard(11) + Ace: 11+11=22 > 21, so Ace=1; stays Hard(12).
            let mut hand = HandState::Hard(HandScore::Value(11));
            hand.push(Card::Ace);
            assert_eq!(hand, HandState::Hard(HandScore::Value(12)));
        }

        #[test]
        fn test_hard_plus_ace_becomes_soft_low() {
            // Hard(5) + Ace: 5+11=16 ≤ 21, so Ace=11 → Soft(16).
            // A subsequent hit that would bust can demote the Ace to 1.
            let mut hand = HandState::Hard(HandScore::Value(5));
            hand.push(Card::Ace);
            assert_eq!(hand, HandState::Soft(HandScore::Value(16)));
        }

        #[test]
        fn test_hard_plus_ace_becomes_soft_10() {
            // Hard(10) + Ace: 10+11=21 → Soft(21).
            // Compares equally with Hard(21) numerically; for `push` the
            // correct result is Soft.
            let mut hand = HandState::Hard(HandScore::Value(10));
            hand.push(Card::Ace);
            assert_eq!(hand, HandState::Soft(HandScore::Value(21)));
        }

        #[test]
        fn test_hard_plus_ace_burst_at_20() {
            // Hard(20) + Ace: 20+11=31 > 21, so Ace=1; 20+1=21 Hard.
            let mut hand = HandState::Hard(HandScore::Value(20));
            hand.push(Card::Ace);
            assert_eq!(hand, HandState::Hard(HandScore::Value(21)));
        }

        #[test]
        fn test_hard_plus_card() {
            let mut hand = HandState::Hard(HandScore::Value(10));
            hand.push(Card::V5);
            assert_eq!(hand, HandState::Hard(HandScore::Value(15)));
        }

        #[test]
        fn test_hard_burst() {
            let mut hand = HandState::Hard(HandScore::Value(15));
            hand.push(Card::V10(TenRank::T));
            assert_eq!(hand, HandState::Hard(HandScore::Burst));
        }

        #[test]
        fn test_soft_stays_soft() {
            let mut hand = HandState::Soft(HandScore::Value(13));
            hand.push(Card::V5);
            assert_eq!(hand, HandState::Soft(HandScore::Value(18)));
        }

        #[test]
        fn test_soft_becomes_hard() {
            let mut hand = HandState::Soft(HandScore::Value(15));
            hand.push(Card::V10(TenRank::T));
            // 15 + 10 = 25 > 21 → 25 - 10 = 15 hard.
            assert_eq!(hand, HandState::Hard(HandScore::Value(15)));
        }

        #[test]
        fn test_soft_plus_ace() {
            let mut hand = HandState::Soft(HandScore::Value(12));
            hand.push(Card::Ace);
            assert_eq!(hand, HandState::Soft(HandScore::Value(13)));
        }

        #[test]
        fn test_pair_expands() {
            let mut hand = HandState::Pair(Card::V8);
            hand.push(Card::V5);
            assert_eq!(hand, HandState::Hard(HandScore::Value(21)));
        }

        #[test]
        fn test_none_single_card() {
            let mut hand = HandState::None;
            hand.push(Card::V7);
            assert_eq!(hand, HandState::Hard(HandScore::Value(7)));
        }
    }

    mod add_operator {
        use super::*;

        #[test]
        fn test_owned() {
            // Hard(10) + Ace → Soft(21) (counting Ace as 11 gives 21).
            // No further hits would be useful, but the correct path
            // representation is Soft.
            let hand = HandState::Hard(HandScore::Value(10));
            let new_hand = hand + Card::Ace;
            assert_eq!(new_hand, HandState::Soft(HandScore::Value(21)));
        }

        #[test]
        fn test_ref() {
            let hand = HandState::Hard(HandScore::Value(10));
            let new_hand = &hand + Card::V5;
            assert_eq!(new_hand, HandState::Hard(HandScore::Value(15)));
            assert_eq!(hand, HandState::Hard(HandScore::Value(10))); // original unchanged
        }
    }

    mod hand_total_ord {
        use super::*;

        #[rstest]
        #[case::value_lt(HandScore::Value(17), HandScore::Value(18))]
        #[case::value_lt_bj(HandScore::Value(21), HandScore::BlackJack)]
        #[case::value_lt_burst(HandScore::Value(21), HandScore::Burst)]
        fn test_less_than(#[case] smaller: HandScore, #[case] larger: HandScore) {
            assert!(smaller < larger);
        }

        #[test]
        fn test_equal() {
            assert_eq!(
                HandScore::BlackJack.cmp(&HandScore::BlackJack),
                Ordering::Equal
            );
        }
    }

    mod hand_state_key {
        use super::*;

        fn sample_states() -> Vec<HandState> {
            let mut v = Vec::new();
            v.push(HandState::None);
            for c in [
                Card::V2,
                Card::V3,
                Card::V8,
                Card::V9,
                Card::V10(TenRank::T),
                Card::V10(TenRank::J),
                Card::V10(TenRank::Q),
                Card::V10(TenRank::K),
                Card::Ace,
            ] {
                v.push(HandState::Pair(c));
            }
            for val in 4..=21 {
                v.push(HandState::Soft(HandScore::Value(val)));
                v.push(HandState::Hard(HandScore::Value(val)));
            }
            v.push(HandState::Soft(HandScore::BlackJack));
            v.push(HandState::Hard(HandScore::Burst));
            v
        }

        #[test]
        fn same_state_maps_to_same_key() {
            let a = HandState::Hard(HandScore::Value(15));
            let b = HandState::Hard(HandScore::Value(15));
            assert_eq!(HandStateKey::from_state(&a), HandStateKey::from_state(&b));
        }

        #[test]
        fn different_states_map_to_different_keys() {
            let states = sample_states();
            let mut keys: Vec<HandStateKey> =
                states.iter().map(HandStateKey::from_state).collect();
            keys.sort();
            keys.dedup();
            assert_eq!(
                keys.len(),
                states.len(),
                "encoding collision: same key for different states"
            );
        }

        #[test]
        fn canonical_sort_is_deterministic() {
            // `HandState::cmp` is technically partial (symmetric Less for
            // Pair vs None), but `HandStateKey` defines a total order
            // over `u16`, so the same multiset always yields the same
            // canonical sequence — important for cache key
            // canonicalization.
            let states = sample_states();
            let mut keys_a: Vec<HandStateKey> =
                states.iter().map(HandStateKey::from_state).collect();
            let mut keys_b = keys_a.clone();
            keys_a.sort();
            // Different initial orders converge to the same sorted sequence.
            keys_b.reverse();
            keys_b.sort();
            assert_eq!(keys_a, keys_b);
        }

        #[test]
        fn ord_is_total() {
            // Derived from `u16`, so always a total order
            // (`HandState::cmp` is not a total order).
            let states = sample_states();
            for a in &states {
                for b in &states {
                    let ka = HandStateKey::from_state(a);
                    let kb = HandStateKey::from_state(b);
                    // Antisymmetry: a < b and b < a cannot both hold.
                    let ab = ka.cmp(&kb);
                    let ba = kb.cmp(&ka);
                    assert_eq!(ab, ba.reverse(), "Ord antisymmetric violated");
                }
            }
        }

        #[test]
        fn fits_in_u16() {
            assert_eq!(std::mem::size_of::<HandStateKey>(), 2);
        }
    }

    mod pack {
        use super::*;

        /// Set of distinct canonical `HandState` values used to verify
        /// `pack` is injective.
        fn distinct_states() -> Vec<HandState> {
            let mut v = vec![HandState::None];
            for c in [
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
            ] {
                v.push(HandState::Pair(c));
            }
            for val in 0..=21 {
                v.push(HandState::Soft(HandScore::Value(val)));
                v.push(HandState::Hard(HandScore::Value(val)));
            }
            v.push(HandState::Soft(HandScore::BlackJack));
            v.push(HandState::Hard(HandScore::Burst));
            v
        }

        #[test]
        fn pack_is_injective_for_distinct_states() {
            let states = distinct_states();
            let mut keys: Vec<u8> = states.iter().map(HandState::pack).collect();
            keys.sort_unstable();
            keys.dedup();
            assert_eq!(
                keys.len(),
                states.len(),
                "pack collision among distinct HandStates"
            );
        }

        #[test]
        fn pack_matches_documented_layout() {
            // Verify the documented byte layout directly.
            assert_eq!(HandState::Soft(HandScore::Value(18)).pack(), 18);
            assert_eq!(HandState::Hard(HandScore::Value(20)).pack(), 0x40 | 0x14);
            assert_eq!(HandState::Soft(HandScore::BlackJack).pack(), 23);
            assert_eq!(HandState::Hard(HandScore::Burst).pack(), 0x40 | 0x16);
            assert_eq!(HandState::Pair(Card::Ace).pack(), 0x80 | (12 << 2));
            assert_eq!(HandState::None.pack(), 0xC0);
        }
    }
}
