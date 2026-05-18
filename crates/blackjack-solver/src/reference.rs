// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 kyohah

//! Naive reference implementation of [`EvSolver`] / [`RoundEvSolver`].
//!
//! ## Scope
//!
//! - **Variant**: only [`Variant::Standard`]. Variant-specific rules
//!   (Free Bet's push-22, Power's 9/10 removal, Lightning's multiplier,
//!   Always 6's fixed dealer card, Infinite's hard-17 stop) are not
//!   evaluated; the heavy methods return [`BjcError::Other`] for
//!   non-Standard variants.
//! - **Splits**: independent sub-hand model — the deck composition for
//!   sub-hand evaluation does not deplete between sub-hands. This is the
//!   standard naive approximation (cf. Nairn 2008 for the exact
//!   treatment).
//! - **Insurance / `OriginalBetOnly` half-bet semantics**: not modeled.
//! - **6-card Charlie**: ignored.
//!
//! ## Performance
//!
//! Exact rational arithmetic over [`Ratio<BigInt>`](EvResult). A single
//! [`EvSolver::ev`] call on a fresh 8-deck shoe can take seconds; a full
//! [`RoundEvSolver::round_ev`] enumeration takes minutes. The reference
//! impl exists for correctness validation and small cases; production
//! use cases should provide their own [`EvSolver`] implementation backed
//! by caching, composition-dependent pruning, or f64 fast paths.

use std::cmp::Ordering;

use blackjack_evaluator::{Card, DealerHand, Deck, HandScore, HandState, TenRank};
use num::bigint::BigInt;
use num::{One, Zero};

use crate::error::BjcError;
use crate::models::rule::{Peek, Rule, Variant};
use crate::traits::{EvSolver, GameState, RoundEvSolver};
use crate::EvResult;

/// Naive [`EvSolver`] / [`RoundEvSolver`] reference implementation.
///
/// See the [module docs](crate::reference) for the supported scope and
/// performance characteristics.
#[derive(Debug, Default, Clone, Copy)]
pub struct NaiveSolver;

// Indices into the 7-element dealer-final-total distribution.
const D_17: usize = 0;
const D_18: usize = 1;
const D_19: usize = 2;
const D_20: usize = 3;
const D_21: usize = 4;
const D_BJ: usize = 5;
const D_BUST: usize = 6;

impl EvSolver for NaiveSolver {
    fn ev(&self, state: &GameState) -> Result<EvResult, BjcError> {
        ensure_standard(&state.rule)?;
        if state.player_hand.is_burst() {
            return Ok(EvResult::from(BigInt::from(-1)));
        }
        let stand = self.ev_stand(state)?;
        let mut best = stand;
        if state.rule.can_hit_state(&state.player_hand) {
            let hit = self.ev_hit(state)?;
            if hit > best {
                best = hit;
            }
        }
        if let Some(d) = self.ev_double(state)?
            && d > best
        {
            best = d;
        }
        if let Some(s) = self.ev_split(state)?
            && s > best
        {
            best = s;
        }
        if let Some(s) = self.ev_surrender(state)
            && s > best
        {
            best = s;
        }
        Ok(best)
    }

    fn ev_stand(&self, state: &GameState) -> Result<EvResult, BjcError> {
        ensure_standard(&state.rule)?;
        Ok(stand_ev(
            &state.player_hand,
            state.dealer_card,
            &state.deck,
            &state.rule,
        ))
    }

    fn ev_hit(&self, state: &GameState) -> Result<EvResult, BjcError> {
        ensure_standard(&state.rule)?;
        if !state.rule.can_hit_state(&state.player_hand) {
            return Err(BjcError::Other("hit not allowed in this state".into()));
        }
        Ok(hit_ev_recursive(
            &state.player_hand,
            state.dealer_card,
            &state.deck,
            &state.rule,
        ))
    }

    fn ev_double(&self, state: &GameState) -> Result<Option<EvResult>, BjcError> {
        ensure_standard(&state.rule)?;
        if !state
            .rule
            .can_double_state(&state.player_hand, state.player_card_count)
        {
            return Ok(None);
        }
        if state.split_count > 0 && !state.rule.double.after_split {
            return Ok(None);
        }
        Ok(Some(double_ev(
            &state.player_hand,
            state.dealer_card,
            &state.deck,
            &state.rule,
        )))
    }

    fn ev_split(&self, state: &GameState) -> Result<Option<EvResult>, BjcError> {
        ensure_standard(&state.rule)?;
        let HandState::Pair(pair_card) = state.player_hand else {
            return Ok(None);
        };
        if !state.rule.can_split_state(&state.player_hand, state.split_count) {
            return Ok(None);
        }
        Ok(Some(split_ev(
            pair_card,
            state.dealer_card,
            &state.deck,
            &state.rule,
            state.split_count,
        )))
    }

    fn ev_surrender(&self, state: &GameState) -> Option<EvResult> {
        if !state
            .rule
            .surrender_offered(state.player_card_count, state.dealer_card)
        {
            return None;
        }
        Some(EvResult::new(BigInt::from(-1), BigInt::from(2)))
    }
}

impl RoundEvSolver for NaiveSolver {
    fn round_ev(&self, rule: &Rule, deck: &Deck) -> Result<EvResult, BjcError> {
        ensure_standard(rule)?;
        Ok(round_ev_enumerate(rule, deck))
    }
}

// ─────────────────────────────────────────────────────────────────────────
// Stand EV
// ─────────────────────────────────────────────────────────────────────────

const WIN_NUM: i64 = 1;
const WIN_DEN: i64 = 1;
const BJ_NUM: i64 = 3;
const BJ_DEN: i64 = 2;

fn stand_ev(player: &HandState, dealer_up: Card, deck: &Deck, rule: &Rule) -> EvResult {
    if player.is_burst() {
        return EvResult::from(BigInt::from(-1));
    }
    let player_bj = player.is_blackjack();
    let player_value = player_total_value(player);

    let dist = dealer_distribution(dealer_up, deck, rule);

    let win = EvResult::new(BigInt::from(WIN_NUM), BigInt::from(WIN_DEN));
    let bj_win = EvResult::new(BigInt::from(BJ_NUM), BigInt::from(BJ_DEN));
    let loss = EvResult::new(BigInt::from(-1), BigInt::from(1));

    let mut ev = EvResult::zero();

    // Dealer bust → player wins.
    let bust_payoff = if player_bj { &bj_win } else { &win };
    ev += bust_payoff * &dist[D_BUST];

    // Dealer BJ → player loses unless player also BJ (push).
    if !player_bj {
        ev += &loss * &dist[D_BJ];
    }

    // Dealer 17..21.
    for (idx, total) in (17..=21).enumerate() {
        let p = &dist[D_17 + idx];
        if player_bj {
            ev += &bj_win * p;
            continue;
        }
        let outcome = match player_value.cmp(&total) {
            Ordering::Greater => &win,
            Ordering::Less => &loss,
            Ordering::Equal => continue,
        };
        ev += outcome * p;
    }
    ev
}

fn player_total_value(player: &HandState) -> usize {
    match player {
        HandState::Soft(HandScore::Value(v)) | HandState::Hard(HandScore::Value(v)) => *v,
        HandState::Soft(HandScore::BlackJack) => 21,
        HandState::Pair(c) => {
            if *c == Card::Ace {
                12
            } else {
                c.value() * 2
            }
        }
        _ => 0,
    }
}

// ─────────────────────────────────────────────────────────────────────────
// Hit EV (recursive)
// ─────────────────────────────────────────────────────────────────────────

fn hit_ev_recursive(player: &HandState, dealer_up: Card, deck: &Deck, rule: &Rule) -> EvResult {
    let total_cards = deck.len();
    if total_cards == 0 {
        return EvResult::zero();
    }
    let denom = BigInt::from(total_cards);
    let mut ev = EvResult::zero();

    for card in Card::iter() {
        let count = deck.count(card);
        if count == 0 {
            continue;
        }
        let prob = EvResult::new(BigInt::from(count), denom.clone());
        let new_hand = player + card;
        let new_deck = deck - card;

        let action_ev = if new_hand.is_burst() {
            EvResult::from(BigInt::from(-1))
        } else if !rule.can_hit_state(&new_hand) {
            stand_ev(&new_hand, dealer_up, &new_deck, rule)
        } else {
            let stand = stand_ev(&new_hand, dealer_up, &new_deck, rule);
            let further = hit_ev_recursive(&new_hand, dealer_up, &new_deck, rule);
            if stand > further { stand } else { further }
        };
        ev += prob * action_ev;
    }
    ev
}

// ─────────────────────────────────────────────────────────────────────────
// Double EV
// ─────────────────────────────────────────────────────────────────────────

fn double_ev(player: &HandState, dealer_up: Card, deck: &Deck, rule: &Rule) -> EvResult {
    let total_cards = deck.len();
    if total_cards == 0 {
        return EvResult::zero();
    }
    let denom = BigInt::from(total_cards);
    let two = EvResult::from(BigInt::from(2));
    let mut ev = EvResult::zero();

    for card in Card::iter() {
        let count = deck.count(card);
        if count == 0 {
            continue;
        }
        let prob = EvResult::new(BigInt::from(count), denom.clone());
        let new_hand = player + card;
        let new_deck = deck - card;
        let stand = stand_ev(&new_hand, dealer_up, &new_deck, rule);
        ev += prob * &two * stand;
    }
    ev
}

// ─────────────────────────────────────────────────────────────────────────
// Split EV (naive: independent sub-hands)
// ─────────────────────────────────────────────────────────────────────────

fn split_ev(
    pair_card: Card,
    dealer_up: Card,
    deck: &Deck,
    rule: &Rule,
    split_count: usize,
) -> EvResult {
    let one_sub = sub_hand_ev(pair_card, dealer_up, deck, rule, split_count + 1);
    let two = EvResult::from(BigInt::from(2));
    two * one_sub
}

fn sub_hand_ev(
    pair_card: Card,
    dealer_up: Card,
    deck: &Deck,
    rule: &Rule,
    new_split_count: usize,
) -> EvResult {
    let total_cards = deck.len();
    if total_cards == 0 {
        return EvResult::zero();
    }
    let denom = BigInt::from(total_cards);
    let initial = HandState::None + pair_card;
    let is_ace = pair_card == Card::Ace;
    let ace_one_card_only = is_ace && !rule.hit_split_aces();
    let mut ev = EvResult::zero();

    for card in Card::iter() {
        let count = deck.count(card);
        if count == 0 {
            continue;
        }
        let prob = EvResult::new(BigInt::from(count), denom.clone());
        let new_hand = (&initial + card).demote_bj_to_21();
        let new_deck = deck - card;

        // Re-split on a re-paired sub-hand.
        if new_hand.is_pair()
            && rule.can_split_state(&new_hand, new_split_count)
        {
            let resplit = split_ev(card, dealer_up, &new_deck, rule, new_split_count);
            ev += prob * resplit;
            continue;
        }

        if ace_one_card_only {
            // Ace pair, no hit on split aces: forced stand.
            let v = stand_ev(&new_hand, dealer_up, &new_deck, rule);
            ev += prob * v;
            continue;
        }

        let sub_state = GameState {
            rule: *rule,
            dealer_card: dealer_up,
            player_hand: new_hand,
            deck: new_deck,
            player_card_count: 2,
            split_count: new_split_count,
        };
        let sub_ev = play_out_sub_hand(&sub_state, is_ace);
        ev += prob * sub_ev;
    }
    ev
}

fn play_out_sub_hand(state: &GameState, was_split_aces: bool) -> EvResult {
    let solver = NaiveSolver;
    let stand = stand_ev(
        &state.player_hand,
        state.dealer_card,
        &state.deck,
        &state.rule,
    );
    if was_split_aces && !state.rule.hit_split_aces() {
        return stand;
    }
    let mut best = stand;

    if state.rule.can_hit_state(&state.player_hand) {
        let hit = hit_ev_recursive(
            &state.player_hand,
            state.dealer_card,
            &state.deck,
            &state.rule,
        );
        if hit > best {
            best = hit;
        }
    }
    if let Ok(Some(d)) = solver.ev_double(state)
        && d > best
    {
        best = d;
    }
    // Surrender after split is not offered; skip.
    best
}

// ─────────────────────────────────────────────────────────────────────────
// Round EV
// ─────────────────────────────────────────────────────────────────────────

fn round_ev_enumerate(rule: &Rule, deck: &Deck) -> EvResult {
    let n = deck.len();
    if n < 3 {
        return EvResult::zero();
    }
    // Probability of an ordered (p1, p2, dealer_up) triple:
    //   count(p1)/n × count(p2 | p1 removed)/(n-1) × count(du | p1,p2 removed)/(n-2)
    let denom = BigInt::from(n) * BigInt::from(n - 1) * BigInt::from(n - 2);
    let mut total = EvResult::zero();

    for p1 in Card::iter() {
        let n1 = deck.count(p1);
        if n1 == 0 {
            continue;
        }
        let d1 = deck - p1;
        for p2 in Card::iter() {
            let n2 = d1.count(p2);
            if n2 == 0 {
                continue;
            }
            let d2 = d1 - p2;
            for du in Card::iter() {
                let n3 = d2.count(du);
                if n3 == 0 {
                    continue;
                }
                let d3 = d2 - du;

                let count = BigInt::from(n1) * BigInt::from(n2) * BigInt::from(n3);
                let prob = EvResult::new(count, denom.clone());

                let hand = HandState::None + p1 + p2;
                let state = GameState {
                    rule: *rule,
                    dealer_card: du,
                    player_hand: hand,
                    deck: d3,
                    player_card_count: 2,
                    split_count: 0,
                };

                let action_ev = NaiveSolver
                    .ev(&state)
                    .expect("standard variant validated upstream");
                total += prob * action_ev;
            }
        }
    }
    total
}

// ─────────────────────────────────────────────────────────────────────────
// Dealer final-total distribution (with peek conditioning)
// ─────────────────────────────────────────────────────────────────────────

/// 7-bucket dealer final-total distribution:
/// `[P(17), P(18), P(19), P(20), P(21), P(BJ), P(bust)]`.
fn dealer_distribution(up: Card, deck: &Deck, rule: &Rule) -> [EvResult; 7] {
    let initial = DealerHand::new(up);
    let peek_active = peek_excludes_bj(rule.peek_surrender.peek, up);
    dealer_dist_recursive(initial, deck, rule.hit_soft_17, 1, up, peek_active)
}

fn dealer_dist_recursive(
    hand: DealerHand,
    deck: &Deck,
    hit_soft_17: bool,
    cards_dealt: usize,
    up: Card,
    peek_active: bool,
) -> [EvResult; 7] {
    let mut result = zero_dist();

    if hand.total > 21 {
        result[D_BUST] = EvResult::one();
        return result;
    }

    let stand = hand.total >= 17 && !(hit_soft_17 && hand.is_soft && hand.total == 17);
    if stand {
        let idx = match hand.total {
            17 => D_17,
            18 => D_18,
            19 => D_19,
            20 => D_20,
            21 => {
                if cards_dealt == 2 && is_bj_combo(up, hand) {
                    D_BJ
                } else {
                    D_21
                }
            }
            _ => unreachable!(),
        };
        result[idx] = EvResult::one();
        return result;
    }

    let n = deck.len();
    if n == 0 {
        return result;
    }

    // Peek conditioning on the hole draw.
    let (effective_n, exclude_bj_card) = if cards_dealt == 1 && peek_active {
        (n - bj_partner_count(up, deck), true)
    } else {
        (n, false)
    };
    if effective_n == 0 {
        return result;
    }
    let denom = BigInt::from(effective_n);

    for card in Card::iter() {
        if exclude_bj_card && would_complete_dealer_bj(up, card) {
            continue;
        }
        let count = deck.count(card);
        if count == 0 {
            continue;
        }
        let prob = EvResult::new(BigInt::from(count), denom.clone());
        let new_hand = hand.add_card(card);
        let new_deck = deck - card;
        let sub = dealer_dist_recursive(
            new_hand,
            &new_deck,
            hit_soft_17,
            cards_dealt + 1,
            up,
            false,
        );
        for (i, p) in sub.iter().enumerate() {
            result[i] += &prob * p;
        }
    }
    result
}

fn zero_dist() -> [EvResult; 7] {
    [
        EvResult::zero(),
        EvResult::zero(),
        EvResult::zero(),
        EvResult::zero(),
        EvResult::zero(),
        EvResult::zero(),
        EvResult::zero(),
    ]
}

fn is_bj_combo(up: Card, hand: DealerHand) -> bool {
    if !hand.is_soft || hand.total != 21 {
        return false;
    }
    matches!(up, Card::Ace | Card::V10(_))
}

fn peek_excludes_bj(peek: Peek, up: Card) -> bool {
    match peek {
        Peek::None => false,
        Peek::AceOnly => matches!(up, Card::Ace),
        Peek::Always => matches!(up, Card::Ace | Card::V10(_)),
    }
}

fn bj_partner_count(up: Card, deck: &Deck) -> usize {
    match up {
        Card::Ace => deck.count(Card::V10(TenRank::T)),
        Card::V10(_) => deck.count(Card::Ace),
        _ => 0,
    }
}

fn would_complete_dealer_bj(up: Card, card: Card) -> bool {
    matches!(
        (up, card),
        (Card::Ace, Card::V10(_)) | (Card::V10(_), Card::Ace)
    )
}

// ─────────────────────────────────────────────────────────────────────────
// Variant guard
// ─────────────────────────────────────────────────────────────────────────

fn ensure_standard(rule: &Rule) -> Result<(), BjcError> {
    match rule.variant {
        Variant::Standard(_) => Ok(()),
        _ => Err(BjcError::Other(
            "NaiveSolver only supports Variant::Standard \
             (non-Standard variants require a custom EvSolver impl)"
                .into(),
        )),
    }
}
