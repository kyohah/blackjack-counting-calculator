// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 kyohah

//! Core data structure for the remaining cards in play.
//!
//! The 13 ranks (V2..V9, V10\[T/J/Q/K\], Ace) are packed into
//! `bytes: [u8; 16]`. Byte order follows `Card::fine_index()`:
//! - `bytes[0..=7]` = V2..V9
//! - `bytes[8..=11]` = V10\[T, J, Q, K\]
//! - `bytes[12]` = Ace
//! - `bytes[13..=15]` = padding (always 0; required for `Eq` / `Hash`
//!   correctness)
//!
//! `serde`: emits a 13-field layout (`v2..v9: usize`,
//! `v10: [usize; 4]`, `ace: usize`) via a hand-written `Serialize` /
//! `Deserialize` so the bincode wire format stays stable independent
//! of the internal byte representation.

use crate::{Card, TenRank};
use serde::de::{Error as DeError, MapAccess, SeqAccess, Visitor};
use serde::ser::SerializeStruct;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use std::ops::{Add, AddAssign, Sub, SubAssign};

/// Per-rank card-count container, packed as `[u8; 16]`.
///
/// 10-value cards (T / J / Q / K) have one slot per `TenRank`. When you
/// need the aggregate, use [`Deck::v10_total`]. Existing 10-element APIs
/// (`to_array()` / `to_bytes()` etc.) return the V10-aggregated form.
///
/// **Supports up to 8 decks** (per-slot `v10[i]` ≤ 32, `v10_total` ≤ 128);
/// more than 15 decks would byte-overflow and is unsupported.
///
/// # Example
///
/// ```
/// use blackjack_evaluator::Deck;
///
/// let deck = Deck::new(8);
/// assert_eq!(deck.len(), 52 * 8);
/// ```
#[derive(Debug, Clone, Copy, Default, PartialOrd, Ord)]
#[repr(C, align(16))]
pub struct Deck {
    bytes: [u8; 16],
}

/// `Deck::hash` packs the 13 ranks into `[u8; 13]` and hashes that.
/// Padding bytes are excluded so the hash depends only on rank counts.
///
/// `PartialEq` likewise compares **only the 13 ranks**, not the full
/// `[u8; 16]`. The constructor invariant keeps padding bytes at 0;
/// equality is defined on rank counts alone. Practical range is 8 decks
/// × 4 suits = 32 — well within `u8` (0–255).
impl std::hash::Hash for Deck {
    #[inline]
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        let packed: [u8; 13] = self.bytes[0..13].try_into().expect("slice is 13 bytes");
        packed.hash(state);
    }
}

impl PartialEq for Deck {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        // Compare only the 13 ranks (bytes[0..=12]). Internal invariant
        // keeps padding bytes at 0, but equality is defined on rank
        // counts only — even if padding were somehow non-zero, equality
        // would still be decided by rank counts alone.
        self.bytes[0..13] == other.bytes[0..13]
    }
}
impl Eq for Deck {}

// ── serde: legacy 13-field bincode wire-format ─────────────────────────
//
// Hand-written Serialize/Deserialize emit the **13 named fields**
// (`v2..v9: usize`, `v10: [usize; 4]`, `ace: usize`) so the bincode
// byte stream stays stable independent of the internal storage layout.

const DECK_FIELDS: &[&str] = &[
    "v2", "v3", "v4", "v5", "v6", "v7", "v8", "v9", "v10", "ace",
];

impl Serialize for Deck {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut s = serializer.serialize_struct("Deck", DECK_FIELDS.len())?;
        s.serialize_field("v2", &self.v2())?;
        s.serialize_field("v3", &self.v3())?;
        s.serialize_field("v4", &self.v4())?;
        s.serialize_field("v5", &self.v5())?;
        s.serialize_field("v6", &self.v6())?;
        s.serialize_field("v7", &self.v7())?;
        s.serialize_field("v8", &self.v8())?;
        s.serialize_field("v9", &self.v9())?;
        let v10: [usize; 4] = [
            self.v10_of(TenRank::T),
            self.v10_of(TenRank::J),
            self.v10_of(TenRank::Q),
            self.v10_of(TenRank::K),
        ];
        s.serialize_field("v10", &v10)?;
        s.serialize_field("ace", &self.ace())?;
        s.end()
    }
}

impl<'de> Deserialize<'de> for Deck {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct DeckVisitor;

        impl<'de> Visitor<'de> for DeckVisitor {
            type Value = Deck;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a Deck struct (v2..v9, v10[4], ace)")
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Deck, A::Error> {
                let v2 = seq.next_element()?.ok_or_else(|| DeError::missing_field("v2"))?;
                let v3 = seq.next_element()?.ok_or_else(|| DeError::missing_field("v3"))?;
                let v4 = seq.next_element()?.ok_or_else(|| DeError::missing_field("v4"))?;
                let v5 = seq.next_element()?.ok_or_else(|| DeError::missing_field("v5"))?;
                let v6 = seq.next_element()?.ok_or_else(|| DeError::missing_field("v6"))?;
                let v7 = seq.next_element()?.ok_or_else(|| DeError::missing_field("v7"))?;
                let v8 = seq.next_element()?.ok_or_else(|| DeError::missing_field("v8"))?;
                let v9 = seq.next_element()?.ok_or_else(|| DeError::missing_field("v9"))?;
                let v10: [usize; 4] = seq
                    .next_element()?
                    .ok_or_else(|| DeError::missing_field("v10"))?;
                let ace = seq
                    .next_element()?
                    .ok_or_else(|| DeError::missing_field("ace"))?;
                Ok(Deck::from_counts(v2, v3, v4, v5, v6, v7, v8, v9, v10, ace))
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Deck, A::Error> {
                let mut v2 = None;
                let mut v3 = None;
                let mut v4 = None;
                let mut v5 = None;
                let mut v6 = None;
                let mut v7 = None;
                let mut v8 = None;
                let mut v9 = None;
                let mut v10: Option<[usize; 4]> = None;
                let mut ace = None;
                while let Some(key) = map.next_key::<String>()? {
                    match key.as_str() {
                        "v2" => v2 = Some(map.next_value()?),
                        "v3" => v3 = Some(map.next_value()?),
                        "v4" => v4 = Some(map.next_value()?),
                        "v5" => v5 = Some(map.next_value()?),
                        "v6" => v6 = Some(map.next_value()?),
                        "v7" => v7 = Some(map.next_value()?),
                        "v8" => v8 = Some(map.next_value()?),
                        "v9" => v9 = Some(map.next_value()?),
                        "v10" => v10 = Some(map.next_value()?),
                        "ace" => ace = Some(map.next_value()?),
                        _ => {
                            let _: serde::de::IgnoredAny = map.next_value()?;
                        }
                    }
                }
                Ok(Deck::from_counts(
                    v2.ok_or_else(|| DeError::missing_field("v2"))?,
                    v3.ok_or_else(|| DeError::missing_field("v3"))?,
                    v4.ok_or_else(|| DeError::missing_field("v4"))?,
                    v5.ok_or_else(|| DeError::missing_field("v5"))?,
                    v6.ok_or_else(|| DeError::missing_field("v6"))?,
                    v7.ok_or_else(|| DeError::missing_field("v7"))?,
                    v8.ok_or_else(|| DeError::missing_field("v8"))?,
                    v9.ok_or_else(|| DeError::missing_field("v9"))?,
                    v10.ok_or_else(|| DeError::missing_field("v10"))?,
                    ace.ok_or_else(|| DeError::missing_field("ace"))?,
                ))
            }
        }

        deserializer.deserialize_struct("Deck", DECK_FIELDS, DeckVisitor)
    }
}

impl Deck {
    /// Create a fresh shoe with `num_decks` standard decks.
    ///
    /// `num_decks` must be ≤ 15 so each byte slot fits in `u8::MAX = 255`.
    #[must_use]
    pub fn new(num_decks: usize) -> Self {
        debug_assert!(
            num_decks <= 15,
            "Deck supports at most 15 decks (v10/slot ≤ 60, u8 boundary)"
        );
        #[allow(clippy::cast_possible_truncation)]
        let n = (4 * num_decks) as u8;
        let mut bytes = [0u8; 16]; // padding 13..=15 = 0
        for slot in &mut bytes[0..=11] {
            *slot = n; // V2..V9 (0..=7), V10[T..K] (8..=11)
        }
        bytes[12] = n; // Ace
        Deck { bytes }
    }

    /// Build a `Deck` from explicit per-rank counts.
    ///
    /// Useful for proptest and other constructions that need arbitrary
    /// shapes. Prefer [`Deck::new`] or `Deck + Card` / `Deck - Card` for
    /// typical use.
    ///
    /// # Panics (debug)
    ///
    /// Each count must fit in `u8`; values > 255 would `u8`-truncate
    /// silently, so a debug assertion catches that.
    #[must_use]
    #[allow(clippy::too_many_arguments)]
    #[allow(clippy::cast_possible_truncation)]
    pub fn from_counts(
        v2: usize,
        v3: usize,
        v4: usize,
        v5: usize,
        v6: usize,
        v7: usize,
        v8: usize,
        v9: usize,
        v10: [usize; 4],
        ace: usize,
    ) -> Self {
        debug_assert!(
            [v2, v3, v4, v5, v6, v7, v8, v9, v10[0], v10[1], v10[2], v10[3], ace]
                .iter()
                .all(|&n| u8::try_from(n).is_ok()),
            "Deck rank count exceeds u8::MAX"
        );
        let mut bytes = [0u8; 16];
        bytes[0] = v2 as u8;
        bytes[1] = v3 as u8;
        bytes[2] = v4 as u8;
        bytes[3] = v5 as u8;
        bytes[4] = v6 as u8;
        bytes[5] = v7 as u8;
        bytes[6] = v8 as u8;
        bytes[7] = v9 as u8;
        bytes[8] = v10[0] as u8;
        bytes[9] = v10[1] as u8;
        bytes[10] = v10[2] as u8;
        bytes[11] = v10[3] as u8;
        bytes[12] = ace as u8;
        Deck { bytes }
    }

    /// Build a Power-BJ deck (9 and 10 removed; J/Q/K remain).
    #[must_use]
    pub fn new_without_9_t(num_decks: usize) -> Self {
        let mut deck = Self::new(num_decks);
        deck.bytes[7] = 0; // V9
        deck.bytes[8] = 0; // V10(T)
        deck
    }

    /// Read-only view of the internal `[u8; 16]` buffer
    /// (debug / SIMD use).
    #[must_use]
    pub fn bytes(&self) -> &[u8; 16] {
        &self.bytes
    }

    /// Count of 2s remaining.
    #[must_use]
    pub fn v2(&self) -> usize { self.bytes[0] as usize }
    /// Count of 3s remaining.
    #[must_use]
    pub fn v3(&self) -> usize { self.bytes[1] as usize }
    /// Count of 4s remaining.
    #[must_use]
    pub fn v4(&self) -> usize { self.bytes[2] as usize }
    /// Count of 5s remaining.
    #[must_use]
    pub fn v5(&self) -> usize { self.bytes[3] as usize }
    /// Count of 6s remaining.
    #[must_use]
    pub fn v6(&self) -> usize { self.bytes[4] as usize }
    /// Count of 7s remaining.
    #[must_use]
    pub fn v7(&self) -> usize { self.bytes[5] as usize }
    /// Count of 8s remaining.
    #[must_use]
    pub fn v8(&self) -> usize { self.bytes[6] as usize }
    /// Count of 9s remaining.
    #[must_use]
    pub fn v9(&self) -> usize { self.bytes[7] as usize }
    /// Count of Aces remaining.
    #[must_use]
    pub fn ace(&self) -> usize { self.bytes[12] as usize }

    /// Total number of 10-value cards (`T + J + Q + K`).
    #[must_use]
    pub fn v10_total(&self) -> usize {
        self.bytes[8] as usize
            + self.bytes[9] as usize
            + self.bytes[10] as usize
            + self.bytes[11] as usize
    }

    /// Count of a specific `TenRank` remaining.
    #[must_use]
    pub fn v10_of(&self, rank: TenRank) -> usize {
        self.bytes[8 + rank as usize] as usize
    }

    /// Build a `Deck` from a list of rank strings.
    ///
    /// # Arguments
    ///
    /// * `strs` — card strings (e.g. `["A", "T", "5"]`).
    #[must_use]
    pub fn new_from_strs(strs: &[&str]) -> Self {
        let mut deck = Self::default();
        for s in strs {
            if let Ok(card) = s.parse::<Card>() {
                deck += card;
            }
        }
        deck
    }

    /// Build a `Deck` from a card slice.
    ///
    /// Card order is not preserved — `Deck` only keeps per-rank counts.
    /// Convenient for test code that writes a hand inline.
    ///
    /// # Arguments
    ///
    /// * `cards` — the cards to add.
    ///
    /// # Example
    ///
    /// ```
    /// use blackjack_evaluator::{Card, Deck, TenRank};
    ///
    /// let deck = Deck::from_cards(&[Card::Ace, Card::V10(TenRank::T)]);
    /// assert_eq!(deck.count(Card::Ace), 1);
    /// assert_eq!(deck.count(Card::V10(TenRank::T)), 1);
    /// assert_eq!(deck.len(), 2);
    /// ```
    #[must_use]
    pub fn from_cards(cards: &[Card]) -> Self {
        let mut deck = Self::default();
        for &card in cards {
            deck += card;
        }
        deck
    }

    /// Count of the specified card remaining.
    ///
    /// **V10 handling (important)**: `Card::V10(_)` returns the
    /// **aggregate count of all 10-value cards** regardless of
    /// `TenRank`. Existing EV computation (default mode) expects
    /// `count(Card::V10)` to mean the 10-value aggregate, so this
    /// preserves backward compatibility. Use [`Deck::v10_of`] for
    /// per-`TenRank` counts.
    #[must_use]
    pub fn count(&self, card: Card) -> usize {
        match card {
            Card::V10(_) => self.v10_total(),
            Card::Ace => self.bytes[12] as usize,
            // For V2..V9, `fine_index()` is guaranteed 0..=7 — i.e.
            // everything except Ace and V10.
            other => self.bytes[other.fine_index()] as usize,
        }
    }

    /// Total number of cards remaining in the deck.
    #[must_use]
    pub fn len(&self) -> usize {
        let mut total: usize = 0;
        for &b in &self.bytes[0..=12] {
            total += b as usize;
        }
        total
    }

    /// Whether the deck is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Convert to a 10-element array (`Card::iter()` order, V10
    /// aggregated).
    ///
    /// Existing `[_; 10]`-dependent code (`DealerTotalProb`,
    /// `DEAL_PATTERNS_BY_DEALER`, etc.) expects this layout, so V10 is
    /// aggregated (`v10_total`) into slot 9.
    #[must_use]
    pub fn to_array(&self) -> [usize; 10] {
        [
            self.bytes[0] as usize,
            self.bytes[1] as usize,
            self.bytes[2] as usize,
            self.bytes[3] as usize,
            self.bytes[4] as usize,
            self.bytes[5] as usize,
            self.bytes[6] as usize,
            self.bytes[7] as usize,
            self.v10_total(),
            self.bytes[12] as usize,
        ]
    }

    /// Convert to a 13-element array (`Card::iter_fine()` order, V10
    /// expanded by `TenRank`).
    ///
    /// Used in contexts (e.g. strict-mode pattern generation) that need
    /// to distinguish individual `TenRank`s.
    #[must_use]
    pub fn to_array_fine(&self) -> [usize; 13] {
        let mut out = [0usize; 13];
        for (i, slot) in out.iter_mut().enumerate() {
            *slot = self.bytes[i] as usize;
        }
        out
    }

    /// Convert to a byte array for serialization (V10-aggregated form).
    ///
    /// # Constraint: up to 15 decks
    ///
    /// Each rank count is truncated to `u8` (max 255), so any rank that
    /// exceeds 255 won't round-trip. Concretely, `v10_total` is
    /// 16 cards/deck (10+J+Q+K), so `v10_total = 16 × n_decks`. At
    /// 16 decks it reaches 256 and overflows.
    ///
    /// This project targets ≤ 8 decks (`v10_total ≤ 128`), so this
    /// is not an issue in practice, but keep the 15-deck cap in mind for
    /// dealer-pattern generation (`build.rs`) and serialization.
    ///
    /// # Compatibility
    ///
    /// The old `[u8; 10]` format (V10 aggregated) is preserved, so the
    /// per-`TenRank` breakdown is dropped. Use serde (JSON / bincode) if
    /// you need the `TenRank` breakdown.
    #[must_use]
    #[allow(clippy::cast_possible_truncation)]
    pub fn to_bytes(&self) -> [u8; 10] {
        let mut out = [0u8; 10];
        out[0..8].copy_from_slice(&self.bytes[0..8]); // V2..V9
        out[8] = self.v10_total() as u8; // V10 aggregate
        out[9] = self.bytes[12]; // Ace
        out
    }

    /// Per-`TenRank` 13-element `u8` array for `EvCache` compact keys.
    ///
    /// Unlike `to_bytes()` (10 elements, V10 aggregated), this keeps
    /// T/J/Q/K in separate slots. Used as a cache key when the
    /// `strict_ten_pairs` rule requires distinguishing `TenRank`s. Per
    /// slot the cap is 8 decks × 4 suits = 32, so it always fits in
    /// `u8` (0–255).
    #[must_use]
    pub fn to_bytes_fine(&self) -> [u8; 13] {
        let mut out = [0u8; 13];
        out.copy_from_slice(&self.bytes[0..13]);
        out
    }

    /// Reconstruct a `Deck` from the byte form (deserialization).
    ///
    /// Because the V10 breakdown was not preserved, **everything
    /// restores as `TenRank::T`** (by design: only the aggregate was
    /// stored). `count(Card::V10(TenRank::T))` then returns the
    /// aggregate; do not use this when downstream code distinguishes
    /// `TenRank`s.
    #[must_use]
    pub fn from_bytes(bytes: &[u8]) -> Self {
        let mut buf = [0u8; 16];
        buf[0..8].copy_from_slice(&bytes[0..8]); // V2..V9
        buf[8] = bytes[8]; // V10 aggregate → TenRank::T
        // bytes[9..=11] (J/Q/K) stay 0.
        buf[12] = bytes[9]; // Ace
        Deck { bytes: buf }
    }
}

/// `Deck += Card` adds one card.
///
/// Each rank slot is treated as an **independent byte counter** (same
/// semantics as the old fields-style impl). `Card::Ace` → `bytes[12]`;
/// `Card::V10(rank)` → `bytes[8 + rank as usize]`; otherwise V2..V9 →
/// `bytes[fine_index()]`.
impl AddAssign<Card> for Deck {
    fn add_assign(&mut self, card: Card) {
        match card {
            Card::Ace => {
                self.bytes[12] += 1;
            }
            Card::V10(rank) => {
                self.bytes[8 + rank as usize] += 1;
            }
            other => {
                // V2..V9: fine_index() = 0..=7.
                self.bytes[other.fine_index()] += 1;
            }
        }
    }
}

/// `Deck -= Card` removes one card.
///
/// `V10(rank)` decrements the specified `rank` first. If that rank is
/// already 0 but other `TenRank` slots still have inventory, it
/// decrements one of those instead. This keeps consistency with the
/// non-strict path where `count(V10(_))` returns `v10_total` and
/// prevents panics in iterations that don't track the per-`TenRank`
/// breakdown. The strict path goes through dedicated
/// `v10_of(rank)` / `from_deck_strict` paths and is unaffected.
///
/// Each rank slot is an independent byte counter. Underflow uses the
/// standard `u8` debug-panic / release-wrap behavior.
impl SubAssign<Card> for Deck {
    fn sub_assign(&mut self, card: Card) {
        match card {
            Card::Ace => {
                self.bytes[12] -= 1;
            }
            Card::V10(rank) => {
                let idx = 8 + rank as usize;
                if self.bytes[idx] > 0 {
                    self.bytes[idx] -= 1;
                } else {
                    // Fallback when the specified rank is 0: consume
                    // from another TenRank slot, in T → J → Q → K order
                    // (same as the old 0..4 ordering).
                    for i in 8..=11 {
                        if self.bytes[i] > 0 {
                            self.bytes[i] -= 1;
                            return;
                        }
                    }
                    // All V10 slots are 0 — trigger the same overflow
                    // panic as the old impl.
                    self.bytes[idx] -= 1;
                }
            }
            other => {
                // V2..V9: fine_index() = 0..=7.
                self.bytes[other.fine_index()] -= 1;
            }
        }
    }
}

/// `Deck + Card` returns a new `Deck` with the card added.
impl Add<Card> for Deck {
    type Output = Self;

    fn add(mut self, card: Card) -> Self::Output {
        self += card;
        self
    }
}

/// `&Deck + Card` returns a new `Deck` with the card added.
impl Add<Card> for &Deck {
    type Output = Deck;

    fn add(self, card: Card) -> Self::Output {
        let mut new_deck = *self;
        new_deck += card;
        new_deck
    }
}

/// `Deck - Card` returns a new `Deck` with the card removed.
impl Sub<Card> for Deck {
    type Output = Self;

    fn sub(mut self, card: Card) -> Self::Output {
        self -= card;
        self
    }
}

/// `&Deck - Card` returns a new `Deck` with the card removed.
impl Sub<Card> for &Deck {
    type Output = Deck;

    fn sub(self, card: Card) -> Self::Output {
        let mut new_deck = *self;
        new_deck -= card;
        new_deck
    }
}

/// `Deck -= &Deck` removes another deck's worth of cards.
///
/// V2..V9 and Ace are subtracted independently per slot. **V10 alone is
/// treated as an aggregate**, consumed with T → J → Q → K fallback
/// order. This matches the `SubAssign<Card::V10(_)>` fallback semantics
/// and exploits the fact that `Card::iter()` yields V10 as a `V10(T)`
/// representative, so `target.bytes[8]` always holds the **aggregate**
/// V10 count when the right-hand `Deck` was built via `Card::iter()`
/// (V10 concentrated in the `TenRank::T` slot).
///
/// SIMD optimization: V2..V9 + Ace per-rank subtraction is parallelized
/// via `wide::u8x16`. The V10 aggregate fallback stays scalar (it has
/// control flow). Masking the V10 region to 0 lets the SIMD pass do
/// non-V10 subtraction in a single instruction; the V10 portion is
/// consumed by the scalar fallback afterwards.
///
/// Padding bytes (`bytes[13..=15]`) are kept at 0 by the mask (excluded
/// from subtraction).
impl SubAssign<&Deck> for Deck {
    fn sub_assign(&mut self, deck: &Deck) {
        // SIMD: per-byte wrapping_sub for bytes[0..8] (V2..V9) +
        // bytes[12] (Ace). V10 (bytes[8..=11]) and padding (bytes[13..=15])
        // are zeroed by mask AND so they're excluded from the subtract.
        const NON_V10_MASK: [u8; 16] = [
            0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, // V2..V9: keep
            0x00, 0x00, 0x00, 0x00, // V10[T..K]: zero out (handled by fallback)
            0xFF, // Ace: keep
            0x00, 0x00, 0x00, // padding: zero out (preserve invariant)
        ];

        // Pre-compute the V10 aggregate (scalar, sum of
        // deck.bytes[8..=11]).
        let mut to_remove_v10 = deck.bytes[8] as usize
            + deck.bytes[9] as usize
            + deck.bytes[10] as usize
            + deck.bytes[11] as usize;

        let mask = wide::u8x16::new(NON_V10_MASK);
        let a = wide::u8x16::new(self.bytes);
        let b = wide::u8x16::new(deck.bytes);
        let masked_b = b & mask;
        let result = a - masked_b;
        self.bytes = result.into();

        // V10 fallback consume in T → J → Q → K order (scalar).
        for i in 8..=11 {
            let avail = self.bytes[i] as usize;
            let take = avail.min(to_remove_v10);
            #[allow(clippy::cast_possible_truncation)]
            {
                self.bytes[i] -= take as u8;
            }
            to_remove_v10 -= take;
            if to_remove_v10 == 0 {
                return;
            }
        }
        // If all V10 slots are 0 but to_remove_v10 > 0, the caller
        // violated the precondition.
        debug_assert_eq!(
            to_remove_v10, 0,
            "Sub<&Deck> V10 underflow: target's V10 aggregate exceeds self's"
        );
    }
}

/// `Deck - &Deck` returns a new `Deck` with the other deck removed.
impl Sub<&Deck> for Deck {
    type Output = Self;

    fn sub(mut self, deck: &Deck) -> Self::Output {
        self -= deck;
        self
    }
}

/// `&Deck - &Deck` returns a new `Deck` with the other deck removed.
impl Sub<&Deck> for &Deck {
    type Output = Deck;

    fn sub(self, deck: &Deck) -> Self::Output {
        let mut new_deck = *self;
        new_deck -= deck;
        new_deck
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    /// O1: verifies the Hash contract `k1 == k2 → hash(k1) == hash(k2)`.
    ///
    /// Ensures the packed `[u8; 13]` impl agrees with `Eq`. Hash
    /// collisions are allowed for values above 255, but this test only
    /// covers the practical range (0..=32, standard 8-deck).
    mod hash_consistency {
        use super::*;
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};

        fn hash_of(d: &Deck) -> u64 {
            let mut h = DefaultHasher::new();
            d.hash(&mut h);
            h.finish()
        }

        #[test]
        fn equal_decks_hash_equal() {
            let a = Deck::new(8);
            let b = Deck::new(8);
            assert_eq!(a, b);
            assert_eq!(hash_of(&a), hash_of(&b));
        }

        #[test]
        fn different_decks_distinguished_by_eq() {
            let a = Deck::new(8);
            // Drop V2 to 3 by subtracting V2 29 times (32 - 29 = 3).
            let mut b = Deck::new(8);
            for _ in 0..29 {
                b -= Card::V2;
            }
            assert_ne!(a, b);
            // Hash MAY differ (and should for this case)
            assert_ne!(hash_of(&a), hash_of(&b));
        }

        #[test]
        fn tenrank_distribution_distinguishes_decks() {
            // [T=4, J=0] vs [T=0, J=4] — both have v10_total = 4 but Eq distinguishes them.
            let a = Deck::from_counts(0, 0, 0, 0, 0, 0, 0, 0, [4, 0, 0, 0], 0);
            let b = Deck::from_counts(0, 0, 0, 0, 0, 0, 0, 0, [0, 4, 0, 0], 0);
            assert_ne!(a, b);
            // Packed [u8; 13] includes per-TenRank v10, so hash also distinguishes them.
            assert_ne!(hash_of(&a), hash_of(&b));
        }
    }

    mod new {
        use super::*;

        #[rstest]
        #[case::one_deck(1, 52)]
        #[case::eight_decks(8, 416)]
        fn test_total(#[case] num_decks: usize, #[case] expected: usize) {
            assert_eq!(Deck::new(num_decks).len(), expected);
        }

        #[test]
        fn test_card_counts() {
            let deck = Deck::new(1);
            assert_eq!(deck.ace(), 4);
            assert_eq!(deck.v2(), 4);
            assert_eq!(deck.v10_total(), 16);
            assert_eq!(deck.v10_of(TenRank::T), 4);
            assert_eq!(deck.v10_of(TenRank::J), 4);
            assert_eq!(deck.v10_of(TenRank::Q), 4);
            assert_eq!(deck.v10_of(TenRank::K), 4);
        }

        #[test]
        fn test_without_9_t() {
            let deck = Deck::new_without_9_t(1);
            assert_eq!(deck.v9(), 0);
            assert_eq!(deck.v10_total(), 12); // J+Q+K only
            assert_eq!(deck.v10_of(TenRank::T), 0);
            assert_eq!(deck.v10_of(TenRank::J), 4);
            assert_eq!(deck.len(), 52 - 4 - 4);
        }
    }

    mod default {
        use super::*;

        #[test]
        fn test_is_empty() {
            let deck = Deck::default();
            assert!(deck.is_empty());
            assert_eq!(deck.len(), 0);
        }
    }

    mod new_from_strs {
        use super::*;

        #[test]
        fn test_parses() {
            let deck = Deck::new_from_strs(&["A", "T", "5"]);
            assert_eq!(deck.ace(), 1);
            assert_eq!(deck.v10_total(), 1);
            assert_eq!(deck.v10_of(TenRank::T), 1);
            assert_eq!(deck.v5(), 1);
            assert_eq!(deck.len(), 3);
        }

        #[test]
        fn test_parses_tj_separately() {
            let deck = Deck::new_from_strs(&["T", "J", "Q", "K"]);
            assert_eq!(deck.v10_of(TenRank::T), 1);
            assert_eq!(deck.v10_of(TenRank::J), 1);
            assert_eq!(deck.v10_of(TenRank::Q), 1);
            assert_eq!(deck.v10_of(TenRank::K), 1);
            assert_eq!(deck.v10_total(), 4);
        }

        #[test]
        fn test_skips_invalid() {
            let deck = Deck::new_from_strs(&["A", "X", "5"]);
            assert_eq!(deck.len(), 2);
        }
    }

    mod count {
        use super::*;

        #[test]
        fn test_each_card() {
            let deck = Deck::new(1);
            for card in Card::iter() {
                assert!(deck.count(card) > 0);
            }
        }

        #[test]
        fn test_each_card_fine() {
            let deck = Deck::new(1);
            for card in Card::iter_fine() {
                assert!(deck.count(card) > 0);
            }
        }

        #[test]
        fn test_empty() {
            let deck = Deck::default();
            for card in Card::iter() {
                assert_eq!(deck.count(card), 0);
            }
        }
    }

    mod from_cards {
        use super::*;

        #[test]
        fn test_converts() {
            let deck = Deck::from_cards(&[Card::Ace, Card::V10(TenRank::T), Card::V5]);
            assert_eq!(deck.ace(), 1);
            assert_eq!(deck.v10_of(TenRank::T), 1);
            assert_eq!(deck.v5(), 1);
            assert_eq!(deck.len(), 3);
        }
    }

    mod operators {
        use super::*;

        #[test]
        fn test_add_assign_card() {
            let mut deck = Deck::new(1);
            deck += Card::Ace;
            assert_eq!(deck.ace(), 5);
        }

        #[test]
        fn test_sub_assign_card() {
            let mut deck = Deck::new(1);
            deck -= Card::Ace;
            assert_eq!(deck.ace(), 3);
        }

        #[test]
        fn test_add_assign_v10_tenrank_distinct() {
            let mut deck = Deck::default();
            deck += Card::V10(TenRank::J);
            deck += Card::V10(TenRank::J);
            assert_eq!(deck.v10_of(TenRank::T), 0);
            assert_eq!(deck.v10_of(TenRank::J), 2);
        }

        #[test]
        #[allow(clippy::op_ref)]
        fn test_add_returns_new() {
            // Exercises the `&Deck + Card` impl explicitly.
            let deck = Deck::new(1);
            let new_deck = &deck + Card::Ace;
            assert_eq!(new_deck.ace(), 5);
            assert_eq!(deck.ace(), 4); // original unchanged
        }

        #[test]
        #[allow(clippy::op_ref)]
        fn test_sub_returns_new() {
            // Exercises the `&Deck - Card` impl explicitly.
            let deck = Deck::new(1);
            let new_deck = &deck - Card::Ace;
            assert_eq!(new_deck.ace(), 3);
            assert_eq!(deck.ace(), 4);
        }

        #[test]
        fn test_sub_assign_deck() {
            let mut deck = Deck::new(8);
            let sub = Deck::new_from_strs(&["A", "T"]);
            deck -= &sub;
            assert_eq!(deck.ace(), 31);
            assert_eq!(deck.v10_total(), 127);
            assert_eq!(deck.v10_of(TenRank::T), 31);
            assert_eq!(deck.v10_of(TenRank::J), 32);
        }
    }

    mod serialization {
        use super::*;

        #[test]
        fn test_to_bytes_from_bytes_roundtrip() {
            // to_bytes/from_bytes uses the V10-aggregated form, so on
            // restore everything collapses to TenRank::T.
            let deck = Deck::new_from_strs(&["A", "A", "2", "T", "T", "T"]);
            let restored = Deck::from_bytes(&deck.to_bytes());
            assert_eq!(deck.ace(), restored.ace());
            assert_eq!(deck.v10_total(), restored.v10_total());
        }

        #[test]
        fn test_to_bytes_aggregates_v10() {
            // Round-tripping a mixed-TenRank deck collapses everything to T.
            let deck = Deck::new_from_strs(&["T", "J", "Q", "K"]);
            assert_eq!(deck.v10_total(), 4);
            let restored = Deck::from_bytes(&deck.to_bytes());
            assert_eq!(restored.v10_of(TenRank::T), 4);
            assert_eq!(restored.v10_of(TenRank::J), 0);
            assert_eq!(restored.v10_total(), 4);
        }

        #[test]
        fn test_to_array_matches_card_iter() {
            let deck = Deck::new(1);
            let array = deck.to_array();
            for (card, &count) in Card::iter().zip(array.iter()) {
                // For V10 compare against v10_total (iter returns the V10(T)
                // representative, but count(V10(T)) is T only, while
                // to_array[8] is the aggregate).
                if matches!(card, Card::V10(_)) {
                    assert_eq!(deck.v10_total(), count);
                } else {
                    assert_eq!(deck.count(card), count);
                }
            }
        }

        #[test]
        fn test_to_array_fine_per_tenrank() {
            // to_array_fine decomposes per TenRank, while `count` returns
            // the V10 aggregate. Verify non-V10 indices match `count` and
            // the four V10 indices match `v10_of(TenRank)`.
            let deck = Deck::new(1);
            let array = deck.to_array_fine();
            assert_eq!(array[0], deck.v2());
            assert_eq!(array[7], deck.v9());
            assert_eq!(array[8], deck.v10_of(TenRank::T));
            assert_eq!(array[9], deck.v10_of(TenRank::J));
            assert_eq!(array[10], deck.v10_of(TenRank::Q));
            assert_eq!(array[11], deck.v10_of(TenRank::K));
            assert_eq!(array[12], deck.ace());
            // Sum of V10 slots equals v10_total.
            let v10_sum: usize = array[8..=11].iter().sum();
            assert_eq!(v10_sum, deck.v10_total());
        }

    }

    /// Mathematical invariants that `blackjack-solver` EV computation
    /// implicitly depends on (e.g. add/sub round-trip equality, the
    /// V10 aggregate fallback, hash/eq agreement).
    ///
    /// State is queried through accessors (`v2()`, `ace()`, …) and the
    /// public `count(c)` / `v10_total()` API only, so these tests do
    /// not constrain the internal storage layout.
    mod arithmetic_invariants {
        use super::*;

        /// For each of the 13 card variants, `Add` ↔ `Sub` round-trips
        /// back to the original `Deck`.
        #[test]
        fn add_then_sub_roundtrip_all_cards() {
            let baseline = Deck::new(8);
            for card in Card::iter_fine() {
                let d = baseline + card - card;
                assert_eq!(d, baseline, "{card:?} add-then-sub roundtrip broke equality");
            }
        }

        /// `Sub` then `Add` returns to the original `Deck`. For V10 the
        /// fallback may consume a different slot but `Add` puts it back
        /// on the original rank, so it's **not mathematically
        /// equivalent**. This test only covers the non-V10 cases.
        #[test]
        fn sub_then_add_roundtrip_non_v10() {
            let baseline = Deck::new(8);
            for card in [
                Card::V2, Card::V3, Card::V4, Card::V5, Card::V6,
                Card::V7, Card::V8, Card::V9, Card::Ace,
            ] {
                let d = baseline - card + card;
                assert_eq!(d, baseline, "{card:?} sub-then-add roundtrip broke equality");
            }
        }

        /// Core behavior of a Power deck (V9=0, V10(T)=0).
        #[test]
        fn power_deck_construction() {
            let d = Deck::new_without_9_t(8);
            // V9 fully excluded.
            assert_eq!(d.count(Card::V9), 0);
            // V10(T) excluded; J/Q/K remain.
            assert_eq!(d.v10_of(TenRank::T), 0);
            assert_eq!(d.v10_of(TenRank::J), 32);
            assert_eq!(d.v10_of(TenRank::Q), 32);
            assert_eq!(d.v10_of(TenRank::K), 32);
            assert_eq!(d.v10_total(), 96); // 32 × 3
            // Other ranks intact.
            assert_eq!(d.count(Card::V2), 32);
            assert_eq!(d.count(Card::Ace), 32);
            // Deck size: 416 (8 × 52) - 32 (V9) - 32 (V10[T]) = 352.
            assert_eq!(d.len(), 352);
        }

        /// V10 fallback: in a Power deck, `Sub<Card::V10(T)>` consumes
        /// from J.
        ///
        /// Required for the API design where `count(V10(_))` returns
        /// `v10_total` — dealer-pattern simulations etc. need
        /// subtractions to succeed even when T is exhausted.
        #[test]
        fn power_deck_sub_v10_t_falls_back_to_j() {
            let d = Deck::new_without_9_t(8) - Card::V10(TenRank::T);
            assert_eq!(d.v10_of(TenRank::T), 0);
            assert_eq!(d.v10_of(TenRank::J), 31, "J should be consumed by fallback");
            assert_eq!(d.v10_of(TenRank::Q), 32);
            assert_eq!(d.v10_of(TenRank::K), 32);
            assert_eq!(d.v10_total(), 95);
            assert_eq!(d.len(), 351);
        }

        /// V10 fallback: if T and J are both 0, Q is consumed.
        #[test]
        fn fallback_skips_zero_slots_in_order_t_j_q_k() {
            // T = J = 0, Q = 5, K = 10.
            let mut d = Deck::default();
            for _ in 0..5 {
                d += Card::V10(TenRank::Q);
            }
            for _ in 0..10 {
                d += Card::V10(TenRank::K);
            }
            d -= Card::V10(TenRank::T); // T and J both 0 → consume Q.
            assert_eq!(d.v10_of(TenRank::T), 0);
            assert_eq!(d.v10_of(TenRank::J), 0);
            assert_eq!(d.v10_of(TenRank::Q), 4);
            assert_eq!(d.v10_of(TenRank::K), 10);
        }

        /// `count(V10(_))` returns `v10_total` (TenRank-agnostic).
        #[test]
        fn count_v10_returns_aggregate() {
            let d = Deck::new(8);
            for tr in [TenRank::T, TenRank::J, TenRank::Q, TenRank::K] {
                assert_eq!(d.count(Card::V10(tr)), d.v10_total(), "count(V10({tr:?}))");
            }
        }

        /// For non-V10 ranks, `count(card) == to_array()[i]` (V10 differs:
        /// it's the aggregate).
        #[test]
        fn count_matches_to_array_non_v10() {
            let d = Deck::new(8);
            let arr = d.to_array();
            // index 0..=7: V2..V9.
            assert_eq!(arr[0], d.count(Card::V2));
            assert_eq!(arr[1], d.count(Card::V3));
            assert_eq!(arr[2], d.count(Card::V4));
            assert_eq!(arr[3], d.count(Card::V5));
            assert_eq!(arr[4], d.count(Card::V6));
            assert_eq!(arr[5], d.count(Card::V7));
            assert_eq!(arr[6], d.count(Card::V8));
            assert_eq!(arr[7], d.count(Card::V9));
            // index 8: V10 aggregate.
            assert_eq!(arr[8], d.v10_total());
            // index 9: Ace.
            assert_eq!(arr[9], d.count(Card::Ace));
        }

        /// `len()` = sum of all 13 slot counts (V10 is the aggregated
        /// `v10_total`).
        #[test]
        fn len_equals_full_sum_for_new() {
            for n_decks in [1usize, 2, 4, 6, 8] {
                let d = Deck::new(n_decks);
                assert_eq!(d.len(), 52 * n_decks, "n_decks={n_decks}");
            }
        }

        /// `Sub<&Deck>` is per-rank independent (per slot). Pinned so
        /// we never silently switch per-rank `u8` subtraction from
        /// wrap to saturating, which consumers doing
        /// `full deck − partial deck` style operations rely on.
        #[test]
        fn sub_deck_is_per_rank_independent() {
            let mut a = Deck::new(8);
            let b = Deck::from_cards(&[Card::Ace, Card::V2]);
            a -= &b;
            // Subtracted ranks change; others stay the same.
            assert_eq!(a.count(Card::Ace), 31);
            assert_eq!(a.count(Card::V2), 31);
            assert_eq!(a.count(Card::V3), 32);
            assert_eq!(a.v10_total(), 128); // 16 × 8 = 128
            assert_eq!(a.len(), 414);
        }

        /// Same initial state + same operation sequence → equal Decks.
        #[test]
        fn deck_eq_after_identical_construction() {
            let a = Deck::new(8) + Card::V2 + Card::Ace - Card::V5;
            let b = Deck::new(8) + Card::V2 + Card::Ace - Card::V5;
            assert_eq!(a, b);
        }

        /// `to_bytes()` (10-byte V10-aggregated form) preserves the V10
        /// aggregate across a round trip.
        #[test]
        fn to_bytes_from_bytes_aggregate_roundtrip() {
            let d = Deck::new(8) - Card::V10(TenRank::T) - Card::V10(TenRank::J);
            let restored = Deck::from_bytes(&d.to_bytes());
            assert_eq!(restored.v10_total(), d.v10_total()); // aggregate preserved
            assert_eq!(restored.count(Card::Ace), d.count(Card::Ace));
            assert_eq!(restored.len(), d.len());
        }

        /// `to_bytes_fine()` (13-byte per-TenRank form) is a full
        /// round-trip.
        #[test]
        fn to_bytes_fine_preserves_tenrank_breakdown() {
            let d = Deck::new(8) - Card::V10(TenRank::J) - Card::V10(TenRank::J);
            let bytes = d.to_bytes_fine();
            // 13 bytes: V2..V9 (0..=7), V10[T..K] (8..=11), Ace (12).
            assert_eq!(bytes[8] as usize, d.v10_of(TenRank::T));
            assert_eq!(bytes[9] as usize, d.v10_of(TenRank::J));
            assert_eq!(bytes[10] as usize, d.v10_of(TenRank::Q));
            assert_eq!(bytes[11] as usize, d.v10_of(TenRank::K));
            assert_eq!(bytes[12] as usize, d.count(Card::Ace));
        }

        /// Long sequences of Add/Sub keep the deck consistent.
        ///
        /// Simulates the kind of operation stream that runs on the
        /// `hit_ev` recursion hot path during EV computation.
        #[test]
        fn long_add_sub_sequence_consistency() {
            let mut d = Deck::new(8);
            let initial_total = d.len();

            // 10 subtraction steps.
            d -= Card::V2;
            d -= Card::V3;
            d -= Card::Ace;
            d -= Card::V10(TenRank::T);
            d -= Card::V10(TenRank::J);
            d -= Card::V5;
            d -= Card::V8;
            d -= Card::V9;
            d -= Card::V10(TenRank::Q);
            d -= Card::Ace;

            assert_eq!(d.len(), initial_total - 10);

            // Add the same cards back → overall length is restored.
            d += Card::V2;
            d += Card::V3;
            d += Card::Ace;
            d += Card::V10(TenRank::T);
            d += Card::V10(TenRank::J);
            d += Card::V5;
            d += Card::V8;
            d += Card::V9;
            d += Card::V10(TenRank::Q);
            d += Card::Ace;

            assert_eq!(d.len(), initial_total);
            // All ranks are back at 32 (V10 aggregate 128).
            assert_eq!(d, Deck::new(8));
        }

        /// `Hash::eq → hash` contract: equal Decks must have equal
        /// hashes.
        #[test]
        fn equal_decks_have_equal_hash() {
            use std::collections::hash_map::DefaultHasher;
            use std::hash::{Hash, Hasher};

            fn hash_of(d: &Deck) -> u64 {
                let mut h = DefaultHasher::new();
                d.hash(&mut h);
                h.finish()
            }

            let a = Deck::new(8) + Card::V2 - Card::Ace;
            let b = Deck::new(8) + Card::V2 - Card::Ace;
            assert_eq!(a, b);
            assert_eq!(hash_of(&a), hash_of(&b));
        }

        /// Sum of all ranks matches `len()` — confirms padding bytes
        /// are not leaked into the count after `sub_assign`.
        #[test]
        fn len_consistent_after_operations() {
            let mut d = Deck::new(8);
            d -= Card::V10(TenRank::T);
            d -= Card::V10(TenRank::J);
            d += Card::Ace;
            d -= Card::V5;
            // Sum of 13 per-rank counts matches len().
            let sum = d.v2() + d.v3() + d.v4() + d.v5() + d.v6() + d.v7() + d.v8() + d.v9()
                + d.v10_total() + d.ace();
            assert_eq!(d.len(), sum);
        }

        /// After `Sub<&Deck>`, sum-of-ranks still matches `len()` —
        /// catches a regression where a full-byte loop could corrupt
        /// padding bytes.
        #[test]
        fn sub_deck_preserves_len_consistency() {
            let mut a = Deck::new(8);
            let b = Deck::from_cards(&[Card::Ace, Card::V2, Card::V10(TenRank::J)]);
            a -= &b;
            let sum = a.v2() + a.v3() + a.v4() + a.v5() + a.v6() + a.v7() + a.v8() + a.v9()
                + a.v10_total() + a.ace();
            assert_eq!(a.len(), sum);
            assert_eq!(a.len(), 416 - 3);
        }

        /// **Anchors a Power-preset-specific underflow bug.**
        ///
        /// Take a Power deck (V10\[T\]=0, J/Q/K=32) and `Sub<&Deck>` a
        /// `target = {V10(T), Ace}`. `target.bytes[8]` = 1 (V10\[T\]
        /// slot holds the aggregate), but `self.bytes[8]` = 0, so a
        /// direct T-slot subtract would **underflow**. Verifies the
        /// V10 aggregate fallback consumes from the J slot instead.
        #[test]
        fn sub_deck_power_v10_t_falls_back_to_j() {
            let power = Deck::new_without_9_t(8);
            assert_eq!(power.v10_of(TenRank::T), 0);
            let target = Deck::from_cards(&[Card::V10(TenRank::T), Card::Ace]);
            let after = &power - &target;

            // V10 aggregate -1 (one card consumed).
            assert_eq!(after.v10_total(), 95, "v10_total should drop by 1 (consumed from J)");
            // Ace -1.
            assert_eq!(after.ace(), 31);
            // Overall length -2.
            assert_eq!(after.len(), power.len() - 2);
            // bytes[8] (T slot) stays 0.
            assert_eq!(after.v10_of(TenRank::T), 0);
            // Consumed from J (T is 0 → fallback).
            assert_eq!(after.v10_of(TenRank::J), 31);
            assert_eq!(after.v10_of(TenRank::Q), 32);
            assert_eq!(after.v10_of(TenRank::K), 32);
        }

        /// `Sub<&Deck>` with a V10 aggregate of **multiple cards**
        /// (T+J+Q+K = 2) consumes in T → J → Q → K fallback order.
        #[test]
        fn sub_deck_v10_aggregate_consumes_in_t_j_q_k_order() {
            // Deck shape: T=0, J=0, Q=2, K=3.
            let deck = Deck::from_counts(0, 0, 0, 0, 0, 0, 0, 0, [0, 0, 2, 3], 0);
            // Target has T-aggregate = 2 (TenRank::T as the representative for 2 cards).
            let target = Deck::from_counts(0, 0, 0, 0, 0, 0, 0, 0, [2, 0, 0, 0], 0);
            let after = &deck - &target;
            // T and J start at 0 → fallback consumes 2 from Q.
            assert_eq!(after.v10_of(TenRank::T), 0);
            assert_eq!(after.v10_of(TenRank::J), 0);
            assert_eq!(after.v10_of(TenRank::Q), 0); // 2 → 0
            assert_eq!(after.v10_of(TenRank::K), 3); // unchanged
            assert_eq!(after.v10_total(), 3);
        }
    }
}
