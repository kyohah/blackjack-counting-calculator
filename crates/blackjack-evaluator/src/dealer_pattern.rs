// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 kyohah

//! Dealer pattern generation types and helpers.
//!
//! Used both from `build.rs` and at runtime.

use std::collections::BTreeMap;

use crate::{Card, Deck};

/// Dealer hand state used during pattern generation.
///
/// Unlike `HandState`, this only tracks soft/hard, specialized for the
/// dealer strategy (stand on 17+).
#[derive(Debug, Clone, Copy)]
pub struct DealerHand {
    /// Current total.
    pub total: usize,
    /// Whether this is a soft hand (Ace counted as 11).
    pub is_soft: bool,
}

impl DealerHand {
    /// Build a dealer hand from its first card.
    #[must_use]
    pub fn new(card: Card) -> Self {
        if card == Card::Ace {
            DealerHand {
                total: 11,
                is_soft: true,
            }
        } else {
            DealerHand {
                total: card.value(),
                is_soft: false,
            }
        }
    }

    /// Return a new hand with one additional card.
    #[must_use]
    pub fn add_card(self, card: Card) -> Self {
        if card == Card::Ace {
            let total_with_11 = self.total + 11;
            if total_with_11 <= 21 {
                DealerHand {
                    total: total_with_11,
                    is_soft: true,
                }
            } else {
                let total_with_1 = self.total + 1;
                if total_with_1 > 21 && self.is_soft {
                    DealerHand {
                        total: total_with_1 - 10,
                        is_soft: false,
                    }
                } else {
                    DealerHand {
                        total: total_with_1,
                        is_soft: self.is_soft,
                    }
                }
            }
        } else {
            let new_total = self.total + card.value();
            if new_total > 21 && self.is_soft {
                DealerHand {
                    total: new_total - 10,
                    is_soft: false,
                }
            } else {
                DealerHand {
                    total: new_total,
                    is_soft: self.is_soft,
                }
            }
        }
    }
}

/// Result classification of a finished dealer hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, strum::EnumIter)]
pub enum HandResult {
    Value17,
    Value18,
    Value19,
    Value20,
    Value21,
    Value22,
    Burst,
    BlackJack,
}

impl HandResult {
    /// Result index (for array slot lookup).
    #[must_use]
    pub fn index(self) -> usize {
        match self {
            HandResult::Value17 => 0,
            HandResult::Value18 => 1,
            HandResult::Value19 => 2,
            HandResult::Value20 => 3,
            HandResult::Value21 => 4,
            HandResult::Value22 => 5,
            HandResult::Burst => 6,
            HandResult::BlackJack => 7,
        }
    }
}

/// Pattern-map builder.
#[derive(Default)]
pub struct PatternBuilder {
    /// Per-result-type pattern maps (8 = number of `HandResult` variants).
    pub patterns: [BTreeMap<Deck, u32>; 8],
}

impl PatternBuilder {
    /// Insert a pattern occurrence.
    pub fn insert(&mut self, result: HandResult, deck: Deck, count: u32) {
        *self.patterns[result.index()].entry(deck).or_insert(0) += count;
    }
}

/// Generate dealer patterns for a given first card (S17: dealer stands on soft 17).
#[must_use]
pub fn generate_patterns_for_card(first_card: Card) -> PatternBuilder {
    generate_patterns_for_card_with_h17(first_card, false)
}

/// Generate dealer patterns for a given first card.
///
/// `hit_soft_17 = true` makes the dealer hit soft 17 (H17); `false` stands
/// (S17, default). Rules that hit on soft 18 etc. are expected to be
/// handled at the variant layer (not implemented here).
#[must_use]
pub fn generate_patterns_for_card_with_h17(
    first_card: Card,
    hit_soft_17: bool,
) -> PatternBuilder {
    let mut result = PatternBuilder::default();
    let initial_hand = DealerHand::new(first_card);
    let initial_deck = Deck::default();

    generate_recursive(
        &mut result,
        initial_hand,
        initial_deck,
        1,
        first_card,
        1,
        hit_soft_17,
    );
    result
}

fn generate_recursive(
    result: &mut PatternBuilder,
    hand: DealerHand,
    drawn_deck: Deck,
    count: u32,
    first_card: Card,
    card_count: usize,
    hit_soft_17: bool,
) {
    // Burst check (22 is tracked as Value22; 23+ is Burst).
    if hand.total > 21 {
        if hand.total == 22 {
            result.insert(HandResult::Value22, drawn_deck, count);
        } else {
            result.insert(HandResult::Burst, drawn_deck, count);
        }
        return;
    }

    let value = hand.total;

    // Blackjack check (21 on the initial two cards).
    if value == 21 && card_count == 2 {
        if first_card == Card::Ace && drawn_deck.v10_total() == 1 {
            result.insert(HandResult::BlackJack, drawn_deck, count);
            return;
        }
        if matches!(first_card, Card::V10(_)) && drawn_deck.ace() == 1 {
            result.insert(HandResult::BlackJack, drawn_deck, count);
            return;
        }
    }

    // Stand at 17+. Under H17 + soft 17, keep hitting.
    if value >= 17 {
        let must_hit = hit_soft_17 && hand.is_soft && value == 17;
        if !must_hit {
            let hand_result = match value {
                17 => HandResult::Value17,
                18 => HandResult::Value18,
                19 => HandResult::Value19,
                20 => HandResult::Value20,
                21 => HandResult::Value21,
                _ => unreachable!(),
            };
            result.insert(hand_result, drawn_deck, count);
            return;
        }
    }

    // Draw next card.
    for card in Card::iter() {
        let new_hand = hand.add_card(card);
        let mut new_deck = drawn_deck;
        new_deck += card;

        generate_recursive(
            result,
            new_hand,
            new_deck,
            count,
            first_card,
            card_count + 1,
            hit_soft_17,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dealer_hand_soft() {
        let hand = DealerHand::new(Card::Ace);
        assert_eq!(hand.total, 11);
        assert!(hand.is_soft);

        let hand = hand.add_card(Card::V6);
        assert_eq!(hand.total, 17);
        assert!(hand.is_soft);
    }

    #[test]
    fn test_dealer_hand_hard() {
        let hand = DealerHand::new(Card::V10(crate::TenRank::T));
        assert_eq!(hand.total, 10);
        assert!(!hand.is_soft);

        let hand = hand.add_card(Card::V7);
        assert_eq!(hand.total, 17);
        assert!(!hand.is_soft);
    }

    #[test]
    fn test_generate_patterns() {
        let patterns = generate_patterns_for_card(Card::Ace);
        // Only one blackjack pattern from an Ace start (Ace + a face card).
        assert_eq!(patterns.patterns[HandResult::BlackJack.index()].len(), 1);
    }
}
