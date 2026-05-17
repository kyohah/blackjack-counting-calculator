// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 kyohah

//! Conversion layer that builds `Rule` from a flat FFI / serialization-
//! friendly value.
//!
//! `RuleParams` is a **value type aimed at the FFI boundary**:
//! - All fields use serializable types (`i32` / `bool` / `String` / `Option<_>`)
//! - Enums are expressed as strings (`"late"`, `"ace_only"`, `"9to11"`, …)
//! - Presets are selected via the `preset` field (`"classic"`, …)
//! - For the `"custom"` preset every other field contributes to the
//!   `RuleBuilder` result.
//!
//! `Rule` itself is strongly typed (enum + struct). The expected FFI flow
//! is `RuleParams` → `Rule::from_params` → pass to EV-computation APIs.
//!
//! Centralizing the string matching here keeps typo / drift contained.

use crate::models::rule::{
    Always6, DoubleRange, FreeBet, Lightning, LightningMultipliers, MaxSplits, Peek,
    PeekSurrenderConfig, Power, Rule, RuleBuilder, Standard, Surrender, SurrenderScope, Variant,
};
use blackjack_evaluator::{Card, TenRank};
use serde::{Deserialize, Serialize};

/// Flat `Rule` representation suited to FFI boundaries.
///
/// Convert to a strong-typed `Rule` via `Rule::from_params`. The `preset`
/// field selects a preset name (`"classic"`, `"free_bet"`, …); when a
/// known preset is set the other fields are ignored. For `"custom"` (or
/// any unknown value) every field is consulted via `RuleBuilder`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
// FFI boundary struct: each rule flag is an orthogonal bool selection,
// kept as independent fields (rather than a state machine) so that
// callers can reflect them 1:1.
#[allow(clippy::struct_excessive_bools)]
pub struct RuleParams {
    /// Preset name: "classic", "free_bet", "power", "infinite",
    /// "lightning", "always6", "single_deck_standard",
    /// "vegas_strip_s17", "vegas_strip_h17", "vegas_double_deck",
    /// "pragmatic_play_classic", "custom".
    pub preset: String,
    /// Deck count (used when preset is "custom").
    pub decks: i32,
    /// Variant: "standard", "power", "free_bet", "lightning".
    pub variant: String,
    pub double_after_split: bool,
    pub hit_split_aces: bool,
    pub six_card_charlie: bool,
    // BJ 3:2 and win 1:1 are hard-coded; non-standard payouts go
    // through a variant rather than parametric multipliers.
    /// Lightning BJ: multiplier earned in the previous round. `None` means
    /// "no multiplier"; `Some(m)` means an m-fold multiplier. Used when
    /// preset = "lightning" or variant = "lightning".
    ///
    /// When any of `multiplier_lteq17..multiplier_bj` is `Some`, those are
    /// taken as per-category multipliers and `current_multiplier` is
    /// ignored.
    pub current_multiplier: Option<i32>,
    /// Lightning BJ per-category multiplier for total ≤ 17. When any of
    /// the category fields is `Some`, all six form a
    /// `LightningMultipliers` via `LightningMultipliers::new(...)`; missing
    /// categories fall back to `current_multiplier` or 1.
    pub multiplier_lteq17: Option<i32>,
    /// Lightning BJ per-category multiplier for player total 18.
    pub multiplier_18: Option<i32>,
    /// Lightning BJ per-category multiplier for player total 19.
    pub multiplier_19: Option<i32>,
    /// Lightning BJ per-category multiplier for player total 20.
    pub multiplier_20: Option<i32>,
    /// Lightning BJ per-category multiplier for player total 21 (non-BJ).
    pub multiplier_21: Option<i32>,
    /// Lightning BJ per-category multiplier for player BJ.
    pub multiplier_bj: Option<i32>,
    /// Surrender rule: "none", "late", "early".
    pub surrender: String,
    /// Whether the dealer hits on soft 17 (fallback used when
    /// `dealer_hit_soft` is the empty string).
    pub hit_soft_17: bool,
    /// Dealer peek: "always", "never", "ace_only".
    pub dealer_peek: String,
    /// Resplit cap (0 = no split allowed; 4 = up to 4 hands).
    pub resplit_limit: i32,
    /// Double restriction: "any", "9to11", "10to11".
    pub double_on: String,
    /// Fixed dealer card index (`None` = unspecified; `Some(4)` =
    /// Always6's V6). 0 = V2, 1 = V3, …, 7 = V9, 8 = V10, 9 = Ace.
    pub always_dealer_card: Option<i32>,
    /// Restrict 10-value pair splits to the same `TenRank` only.
    pub strict_ten_pairs: bool,
    /// Allow double-down on soft hands.
    pub double_soft: bool,
    /// Allow Ace resplit.
    pub resplit_aces: bool,
    /// Dealer soft-hand threshold. Empty string falls back to the
    /// `hit_soft_17` bool field:
    /// - "stand_all" | "s17" | "" → `hit_soft_17 = false` (S17)
    /// - "h17" | "hit_soft_17" → `hit_soft_17 = true` (H17)
    ///
    /// H18 / H19 are intentionally not parameters here; encode them
    /// via a dedicated variant if needed.
    pub dealer_hit_soft: String,
    /// Dealer up-card range eligible for surrender:
    /// - "all" (default) → All
    /// - "ace_only" → AceOnly
    /// - "ten_only" → TenOnly
    /// - "ace_or_ten" → AceOrTen
    pub surrender_scope: String,
    /// Forbid hard hits at or above this total (e.g. A12 rule). `None`
    /// disables the rule.
    pub no_hit_hard_at: Option<i32>,
}

impl Rule {
    /// Build a `Rule` from `RuleParams`.
    ///
    /// - A known preset name (`"classic"`, …) returns the preset
    ///   definition directly (other fields ignored).
    /// - `"custom"` or any unknown preset assembles a rule via
    ///   `RuleBuilder` using all relevant fields.
    #[must_use]
    pub fn from_params(params: &RuleParams) -> Rule {
        match params.preset.as_str() {
            "classic" => Rule::default(),
            "single_deck_standard" => Rule::single_deck_standard(),
            "vegas_strip_s17" => Rule::vegas_strip_s17(),
            "vegas_strip_h17" => Rule::vegas_strip_h17(),
            "vegas_double_deck" => Rule::vegas_double_deck(),
            "free_bet" => Rule::evolution_free_bet(),
            "power" => Rule::evolution_power(),
            "infinite" => Rule::evolution_infinite(),
            "always6" => Rule::evolution_always6(),
            "pragmatic_play_classic" => RuleBuilder::new().double_after_split(true).build(),
            "lightning" => match resolve_lightning_multipliers(params) {
                Some(mults) => Rule::evolution_lightning_with_multipliers(mults),
                None => Rule::default(),
            },
            _ => build_custom_rule(params),
        }
    }
}

/// Derive `LightningMultipliers` from the Lightning-related fields of
/// `RuleParams`.
///
/// Priority:
/// 1. Any of `multiplier_lteq17..multiplier_bj` is `Some` → build
///    per-category (unset categories fall back to `current_multiplier`,
///    or 1 if that is also unset).
/// 2. `current_multiplier` is `Some(>0)` → `uniform(m)` (simple single-value path).
/// 3. Otherwise → `None` (= no multiplier; behaves like
///    `evolution_lightning()`).
fn resolve_lightning_multipliers(params: &RuleParams) -> Option<LightningMultipliers> {
    // i32 is the FFI sentinel representation (negative ≈ "unset"). Use
    // `usize::try_from` to convert non-negative values to `usize`;
    // negatives / overflows become `None`.
    let to_usize = |m: i32| usize::try_from(m).ok();
    let fallback = params.current_multiplier.filter(|&m| m > 0).and_then(to_usize);
    let any_category_set = params.multiplier_lteq17.is_some()
        || params.multiplier_18.is_some()
        || params.multiplier_19.is_some()
        || params.multiplier_20.is_some()
        || params.multiplier_21.is_some()
        || params.multiplier_bj.is_some();
    if any_category_set {
        let default_cat = fallback.unwrap_or(1);
        let resolve = |opt: Option<i32>| opt.and_then(to_usize).unwrap_or(default_cat);
        Some(LightningMultipliers {
            m_le_17: resolve(params.multiplier_lteq17),
            m_18: resolve(params.multiplier_18),
            m_19: resolve(params.multiplier_19),
            m_20: resolve(params.multiplier_20),
            m_21: resolve(params.multiplier_21),
            m_bj: resolve(params.multiplier_bj),
        })
    } else {
        fallback.map(LightningMultipliers::uniform)
    }
}

// `RuleParams` arrives over FFI as `i32` (negative values are "unset"
// sentinels). The bridge layer is expected to validate before calling,
// so we allow the `as usize` cast here. Adding `debug_assert` bounds
// checks would also be valid; the current fail-fast panic is acceptable
// (signals a validator bug).
#[allow(clippy::cast_sign_loss)]
fn build_custom_rule(params: &RuleParams) -> Rule {
    let variant = if let Some(idx) = params.always_dealer_card {
        // Custom rule from FFI: allow any dealer card; payout defaults to
        // 0.61:1.
        Variant::Always6(Always6 {
            dealer_card: index_to_card(idx as usize),
            win_payout: crate::models::rule::Payout::custom(61, 100),
        })
    } else {
        match params.variant.as_str() {
            "power" => Variant::Power(Power),
            "free_bet" => Variant::FreeBet(FreeBet),
            "lightning" => match resolve_lightning_multipliers(params) {
                Some(multipliers) => Variant::Lightning(Lightning { multipliers }),
                None => Variant::Standard(Standard),
            },
            _ => Variant::Standard(Standard),
        }
    };
    // NOTE: multiplier_bj_* / multiplier_win_* params are ignored because
    // BJ 3:2 / win 1:1 are hard-coded (Standard worldwide). Non-standard
    // payouts should be implemented via a dedicated variant.
    // dealer_hit_soft: "h17" / "hit_soft_17" → true; anything else
    // (including the empty string) falls back to the `hit_soft_17` bool.
    // H18 / H19 were removed (planned to live as variants).
    let hit_soft_17 = parse_hit_soft_17(&params.dealer_hit_soft).unwrap_or(params.hit_soft_17);
    RuleBuilder::new()
        .decks(parse_decks(params.decks as usize))
        .variant(variant)
        .double_after_split(params.double_after_split)
        .hit_split_aces(params.hit_split_aces)
        .six_card_charlie(params.six_card_charlie)
        .peek_surrender(parse_peek_surrender(
            &params.dealer_peek,
            &params.surrender,
        ))
        .hit_soft_17(hit_soft_17)
        .max_splits(parse_max_splits(params.resplit_limit as usize + 1))
        .double_on(parse_double_on(&params.double_on))
        .strict_ten_pairs(params.strict_ten_pairs)
        .double_soft(params.double_soft)
        .resplit_aces(params.resplit_aces)
        .surrender_scope(parse_surrender_scope(&params.surrender_scope))
        .no_hit_hard_at(params.no_hit_hard_at.map(|n| n as usize))
        .build()
}

fn parse_peek_surrender(peek: &str, surrender: &str) -> PeekSurrenderConfig {
    // The scope is overwritten later by `surrender_scope(...)`, so the
    // initial value `All` is sufficient here.
    let scope = SurrenderScope::All;
    let peek_kind = match peek {
        "never" => Peek::None,
        "always" => Peek::Always,
        _ => Peek::AceOnly,
    };
    let surrender_kind = match (peek, surrender) {
        ("never", "early") => Surrender::Early(scope),
        ("never", _) => Surrender::None,
        (_, "late") => Surrender::Late(scope),
        (_, "early") => Surrender::Early(scope),
        _ => Surrender::None,
    };
    PeekSurrenderConfig::new(peek_kind, surrender_kind)
}

fn parse_double_on(s: &str) -> DoubleRange {
    match s {
        "9to11" => DoubleRange::Only9To11,
        "10to11" => DoubleRange::Only10To11,
        "11" => DoubleRange::Only11,
        _ => DoubleRange::Any,
    }
}

/// Clamp-convert FFI's `resplit_limit + 1` (`usize`) into the
/// `MaxSplits` enum. Values of 0 or 4+ are clamped to `Three`
/// (4 hands — the worldwide maximum).
fn parse_max_splits(n: usize) -> MaxSplits {
    match n {
        0 | 1 => MaxSplits::One,
        2 => MaxSplits::Two,
        _ => MaxSplits::Three,
    }
}

/// Clamp-convert FFI's `decks: i32` (`usize`) into the `Decks` enum.
/// Values outside {1, 2, 4, 6, 8} are rounded to the nearest standard.
fn parse_decks(n: usize) -> crate::models::rule::Decks {
    use crate::models::rule::Decks;
    match n {
        0 | 1 => Decks::One,
        2 | 3 => Decks::Two,
        4 | 5 => Decks::Four,
        6 | 7 => Decks::Six,
        _ => Decks::Eight,
    }
}

fn parse_surrender_scope(s: &str) -> SurrenderScope {
    match s {
        "ace_only" => SurrenderScope::AceOnly,
        "ten_only" => SurrenderScope::TenOnly,
        "ace_or_ten" => SurrenderScope::AceOrTen,
        _ => SurrenderScope::All,
    }
}

fn parse_hit_soft_17(s: &str) -> Option<bool> {
    match s {
        "stand_all" | "s17" => Some(false),
        "h17" | "hit_soft_17" => Some(true),
        _ => None,
    }
}

/// Convert the `always_dealer_card` index into a `Card`.
/// 0 = V2, 1 = V3, …, 7 = V9, 8 = V10(T), 9 = Ace.
fn index_to_card(i: usize) -> Card {
    match i {
        0 => Card::V2,
        1 => Card::V3,
        2 => Card::V4,
        3 => Card::V5,
        4 => Card::V6,
        5 => Card::V7,
        6 => Card::V8,
        7 => Card::V9,
        8 => Card::V10(TenRank::T),
        9 => Card::Ace,
        _ => panic!("invalid card index for always_dealer_card: {i}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::rule::Decks;

    /// `RuleParams` with all fields at their default values. Each test
    /// starts from this baseline and overwrites only the fields it cares
    /// about.
    fn base_params() -> RuleParams {
        RuleParams {
            preset: String::from("custom"),
            decks: 8,
            variant: String::from("standard"),
            double_after_split: false,
            hit_split_aces: false,
            six_card_charlie: false,
            current_multiplier: None,
            multiplier_lteq17: None,
            multiplier_18: None,
            multiplier_19: None,
            multiplier_20: None,
            multiplier_21: None,
            multiplier_bj: None,
            surrender: String::from("none"),
            hit_soft_17: false,
            dealer_peek: String::from("ace_only"),
            resplit_limit: 0,
            double_on: String::from("any"),
            always_dealer_card: None,
            strict_ten_pairs: false,
            double_soft: true,
            resplit_aces: true,
            dealer_hit_soft: String::new(),
            surrender_scope: String::from("all"),
            no_hit_hard_at: None,
        }
    }

    #[test]
    fn preset_classic_ignores_other_fields() {
        let mut params = base_params();
        params.preset = String::from("classic");
        params.decks = 1; // should be ignored
        let rule = Rule::from_params(&params);
        assert_eq!(rule, Rule::default());
    }

    #[test]
    fn preset_free_bet() {
        let params = RuleParams {
            preset: String::from("free_bet"),
            ..base_params()
        };
        assert_eq!(Rule::from_params(&params), Rule::evolution_free_bet());
    }

    #[test]
    fn preset_lightning_with_multiplier() {
        let params = RuleParams {
            preset: String::from("lightning"),
            current_multiplier: Some(5),
            ..base_params()
        };
        assert_eq!(
            Rule::from_params(&params),
            Rule::evolution_lightning_with_multiplier(5)
        );
    }

    #[test]
    fn preset_lightning_without_multiplier() {
        let params = RuleParams {
            preset: String::from("lightning"),
            current_multiplier: None,
            ..base_params()
        };
        assert_eq!(Rule::from_params(&params), Rule::default());
    }

    #[test]
    fn preset_lightning_per_category_multipliers() {
        let params = RuleParams {
            preset: String::from("lightning"),
            current_multiplier: None,
            multiplier_lteq17: Some(2),
            multiplier_18: Some(3),
            multiplier_19: Some(5),
            multiplier_20: Some(8),
            multiplier_21: Some(15),
            multiplier_bj: Some(25),
            ..base_params()
        };
        let rule = Rule::from_params(&params);
        let expected = Rule::evolution_lightning_with_multipliers(LightningMultipliers {
            m_le_17: 2,
            m_18: 3,
            m_19: 5,
            m_20: 8,
            m_21: 15,
            m_bj: 25,
        });
        assert_eq!(rule, expected);
    }

    #[test]
    fn preset_lightning_partial_category_falls_back_to_current_multiplier() {
        // Only m_21 set per-category; the rest fall back to
        // current_multiplier=3.
        let params = RuleParams {
            preset: String::from("lightning"),
            current_multiplier: Some(3),
            multiplier_21: Some(15),
            ..base_params()
        };
        let rule = Rule::from_params(&params);
        let expected = Rule::evolution_lightning_with_multipliers(LightningMultipliers {
            m_le_17: 3,
            m_18: 3,
            m_19: 3,
            m_20: 3,
            m_21: 15,
            m_bj: 3,
        });
        assert_eq!(rule, expected);
    }

    #[test]
    fn unknown_preset_falls_back_to_custom() {
        let mut params = base_params();
        params.preset = String::from("unknown_preset");
        params.decks = 4;
        let rule = Rule::from_params(&params);
        assert_eq!(rule.decks, Decks::Four);
    }

    #[test]
    fn custom_decks_and_h17() {
        let params = RuleParams {
            decks: 6,
            hit_soft_17: true,
            ..base_params()
        };
        let rule = Rule::from_params(&params);
        assert_eq!(rule.decks, Decks::Six);
        assert!(rule.hit_soft_17);
    }

    #[test]
    fn custom_dealer_hit_soft_overrides_bool() {
        // Verify that the dealer_hit_soft string overrides the
        // hit_soft_17 bool in both directions.
        let mut params = base_params();
        params.hit_soft_17 = false;
        params.dealer_hit_soft = String::from("h17");
        let rule = Rule::from_params(&params);
        assert!(rule.hit_soft_17);
        // Reverse direction: hit_soft_17 = true gets forced to false by
        // "s17".
        let mut params = base_params();
        params.hit_soft_17 = true;
        params.dealer_hit_soft = String::from("s17");
        let rule = Rule::from_params(&params);
        assert!(!rule.hit_soft_17);
    }

    #[test]
    fn custom_surrender_late_with_ace_only_peek() {
        let mut params = base_params();
        params.surrender = String::from("late");
        params.dealer_peek = String::from("ace_only");
        let rule = Rule::from_params(&params);
        assert_eq!(
            rule.peek_surrender,
            PeekSurrenderConfig::new(Peek::AceOnly, Surrender::Late(SurrenderScope::All))
        );
    }

    #[test]
    fn custom_surrender_early_no_peek() {
        let mut params = base_params();
        params.surrender = String::from("early");
        params.dealer_peek = String::from("never");
        let rule = Rule::from_params(&params);
        assert_eq!(
            rule.peek_surrender,
            PeekSurrenderConfig::new(Peek::None, Surrender::Early(SurrenderScope::All))
        );
    }

    #[test]
    fn custom_double_on_9to11() {
        let mut params = base_params();
        params.double_on = String::from("9to11");
        assert_eq!(Rule::from_params(&params).double.range, DoubleRange::Only9To11);
    }

    #[test]
    fn custom_double_on_only_11() {
        let mut params = base_params();
        params.double_on = String::from("11");
        assert_eq!(Rule::from_params(&params).double.range, DoubleRange::Only11);
    }

    #[test]
    fn custom_resplit_limit_to_max_splits() {
        // resplit_limit = N → max_splits = min(N + 1, 3) (clamped to the
        // MaxSplits enum max of 3).
        let mut params = base_params();
        params.resplit_limit = 1;
        assert_eq!(Rule::from_params(&params).max_splits(), 2);
        params.resplit_limit = 2;
        assert_eq!(Rule::from_params(&params).max_splits(), 3);
        params.resplit_limit = 3;
        assert_eq!(Rule::from_params(&params).max_splits(), 3); // clamped
        params.resplit_limit = 10;
        assert_eq!(Rule::from_params(&params).max_splits(), 3); // clamped
    }

    #[test]
    fn custom_six_card_charlie() {
        let mut params = base_params();
        params.six_card_charlie = true;
        let rule = Rule::from_params(&params);
        assert!(rule.six_card_charlie);
    }

    #[test]
    fn custom_surrender_scope() {
        let mut params = base_params();
        params.surrender = String::from("late");
        params.surrender_scope = String::from("ace_only");
        assert_eq!(
            Rule::from_params(&params).surrender_scope(),
            Some(SurrenderScope::AceOnly)
        );
    }

    #[test]
    fn custom_always_dealer_card_forces_always6_variant() {
        let mut params = base_params();
        params.always_dealer_card = Some(4); // V6
        let rule = Rule::from_params(&params);
        assert!(matches!(rule.variant, Variant::Always6(_)));
    }

    #[test]
    fn custom_variant_lightning_uses_current_multiplier() {
        let mut params = base_params();
        params.variant = String::from("lightning");
        params.current_multiplier = Some(8);
        let rule = Rule::from_params(&params);
        match rule.variant {
            Variant::Lightning(l) => assert_eq!(l.multipliers, LightningMultipliers::uniform(8)),
            _ => panic!("expected Lightning variant"),
        }
    }
}
