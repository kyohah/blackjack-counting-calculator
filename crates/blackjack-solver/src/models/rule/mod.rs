// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 kyohah

//! Blackjack game-rule configuration module.

pub mod params;
pub mod variants;
pub use params::RuleParams;
pub use variants::{Always6, FreeBet, Infinite, Lightning, LightningMultipliers, Power, Standard};

use blackjack_evaluator::Card;
use serde::{Deserialize, Serialize};

/// Dealer-upcard scope for which Late / Early Surrender is offered
/// (A4 / A5).
///
/// Used in combination with `Surrender::Late(scope)` /
/// `Surrender::Early(scope)`. The default `All` matches the legacy
/// behavior (surrender on any upcard).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SurrenderScope {
    /// Surrender on any dealer upcard (legacy default).
    All,
    /// Only when the dealer upcard is Ace (A4; some European ENHC).
    AceOnly,
    /// Only when the dealer upcard is 10-value (A5; rare).
    TenOnly,
    /// Only when the dealer upcard is Ace or 10-value (A4+A5 combined,
    /// some European ENHC).
    AceOrTen,
}

impl SurrenderScope {
    /// Whether this scope allows surrender against the given upcard.
    #[must_use]
    pub fn allows(&self, upcard: Card) -> bool {
        let is_ten = matches!(upcard, Card::V10(_));
        let is_ace = matches!(upcard, Card::Ace);
        match self {
            Self::All => true,
            Self::AceOnly => is_ace,
            Self::TenOnly => is_ten,
            Self::AceOrTen => is_ace || is_ten,
        }
    }
}

/// Dealer hole-card peek scope.
///
/// Peek = the dealer checks for blackjack against the hole card based on
/// the upcard. `None` = no peek (ENHC); `AceOnly` = Evolution standard;
/// `Always` = US standard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Peek {
    /// No peek (European ENHC). Dealer BJ is revealed at the end of the
    /// round.
    None,
    /// Peek only when the upcard is Ace (Evolution standard).
    AceOnly,
    /// Peek on both Ace and 10-value upcards (US standard).
    Always,
}

/// Surrender offering type. The scope is embedded inside the
/// `Early` / `Late` variants, removing the dead `None + scope`
/// combination.
///
/// # Invariants (caller-validated; not enforced by the type)
///
/// - `Surrender::Late(_)` cannot be combined with `Peek::None`
///   (Late presupposes a BJ check, so it makes no sense without peek).
/// - `Surrender::OriginalBetOnly` cannot be combined with
///   `Peek::AceOnly` / `Always` (OBO is a NoPeek variant; under WithPeek
///   the bet is not forfeited).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Surrender {
    /// No surrender.
    None,
    /// Early surrender (allowed before the dealer BJ check). Scope
    /// restricts the upcard.
    Early(SurrenderScope),
    /// Late surrender (only after the dealer BJ check). Scope restricts
    /// the upcard. Type invariant: presupposes `Peek != None`.
    Late(SurrenderScope),
    /// OBO (Original Bet Only): European ENHC variant. On dealer BJ,
    /// additional bets (double / split) are refunded — only the
    /// original bet is forfeited. Mathematically equivalent to
    /// `Peek::Always` peek correction, but in rule terms it's a NoPeek
    /// variant. Type invariant: presupposes `Peek == None`.
    OriginalBetOnly,
}

impl Surrender {
    /// Returns the scope (only for `Early` / `Late`). `None` and
    /// `OriginalBetOnly` carry no scope.
    #[must_use]
    pub const fn scope(self) -> Option<SurrenderScope> {
        match self {
            Self::None | Self::OriginalBetOnly => None,
            Self::Late(s) | Self::Early(s) => Some(s),
        }
    }

    /// Whether surrender is offered (anything but `None`).
    #[must_use]
    pub const fn is_enabled(self) -> bool {
        !matches!(self, Self::None)
    }
}

/// Dealer peek + surrender configuration.
///
/// Two orthogonal axes (`peek` and `surrender`). Some combinations
/// (`Peek::None + Surrender::Late`,
/// `Peek::AceOnly/Always + Surrender::OriginalBetOnly`) are nonsensical
/// — callers should validate before constructing a [`Rule`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PeekSurrenderConfig {
    pub peek: Peek,
    pub surrender: Surrender,
}

impl PeekSurrenderConfig {
    /// Construct a new `PeekSurrenderConfig`.
    #[must_use]
    pub const fn new(peek: Peek, surrender: Surrender) -> Self {
        Self { peek, surrender }
    }
}

impl Default for PeekSurrenderConfig {
    fn default() -> Self {
        // Evolution Classic: AceOnly peek + No surrender
        Self { peek: Peek::AceOnly, surrender: Surrender::None }
    }
}

/// Hand-total range eligible for double down.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum DoubleRange {
    /// Double on any 2 cards.
    Any,
    /// Double on totals 9, 10, 11 only.
    Only9To11,
    /// Double on totals 10, 11 only.
    Only10To11,
    /// Double on total 11 only (A2; Pharaoh's Palace Macau etc.).
    Only11,
}

/// Combined double-down rule configuration.
///
/// Groups three orthogonal axes:
/// `range` (total-based constraint),
/// `after_split` (availability after a split),
/// and `soft_allowed` (hand-category constraint).
/// The Reno rule is `Only9To11` together with `!soft_allowed`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct DoubleConfig {
    /// Total-based double constraint.
    pub range: DoubleRange,
    /// Whether double is allowed after a split (legacy
    /// `double_after_split`).
    pub after_split: bool,
    /// Whether double is allowed on soft hands (legacy `double_soft`, A3).
    pub soft_allowed: bool,
}

impl Default for DoubleConfig {
    fn default() -> Self {
        Self {
            range: DoubleRange::Any,
            after_split: false,
            soft_allowed: true,
        }
    }
}

/// Payout fraction (num/den).
///
/// **Use cases**: primarily expresses non-standard variant-specific
/// payouts.
/// - [`Always6::win_payout`]: 0.61:1 = `Payout::custom(61, 100)`.
/// - Future variants with bespoke payouts.
///
/// BJ 3:2 and regular 1:1 are hard-coded as Standard's world default and
/// do not need `Payout` to express.
///
/// `den: NonZeroUsize` rules out divide-by-zero at the type level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Payout {
    /// 1:1 (even-money payout).
    Even,
    /// 3:2 (world-standard blackjack).
    Bj32,
    /// Arbitrary ratio (e.g. Always6's 0.61:1). `den: NonZeroUsize`
    /// excludes divide-by-zero.
    Custom { num: usize, den: std::num::NonZeroUsize },
}

impl Payout {
    /// 3:2 (standard BJ payout).
    #[must_use]
    pub const fn three_to_two() -> Self {
        Self::Bj32
    }

    /// 1:1 (standard win payout).
    #[must_use]
    pub const fn even() -> Self {
        Self::Even
    }

    /// `(num, den)` tuple form (used as a multiplier in EV computation).
    #[must_use]
    pub const fn as_tuple(self) -> (usize, usize) {
        match self {
            Self::Even => (1, 1),
            Self::Bj32 => (3, 2),
            Self::Custom { num, den } => (num, den.get()),
        }
    }

    /// Numerator.
    #[must_use]
    pub const fn num(self) -> usize {
        self.as_tuple().0
    }

    /// Denominator (always >= 1).
    #[must_use]
    pub const fn den(self) -> usize {
        self.as_tuple().1
    }

    /// Build a custom ratio (zero denominator forbidden).
    ///
    /// # Panics
    ///
    /// Panics if `den == 0`.
    #[must_use]
    pub fn custom(num: usize, den: usize) -> Self {
        let den = std::num::NonZeroUsize::new(den).expect("Payout denominator must be non-zero");
        Self::Custom { num, den }
    }
}

impl From<(usize, usize)> for Payout {
    /// Build a `Payout` from `(num, den)`. Common ratios map to their
    /// dedicated variant; everything else becomes `Custom`.
    ///
    /// # Panics
    ///
    /// Panics if `den == 0`.
    fn from((num, den): (usize, usize)) -> Self {
        match (num, den) {
            (1, 1) => Self::Even,
            (3, 2) => Self::Bj32,
            _ => Self::custom(num, den),
        }
    }
}

/// How sub-hands behave after an Ace pair split.
///
/// `StandOnly` draws one card to each sub-hand and forces stand (Macau /
/// Vegas standard). `HitAllowed { resplit }` allows hitting on Ace
/// sub-hands; `resplit` controls whether re-splits are allowed when an
/// A+A pair appears again (some Atlantic City rules).
///
/// Encoding two related flags in a single enum forbids the dead state
/// where re-split would be meaningful but hitting is disabled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum AceSplitPolicy {
    /// After an Ace split, each sub-hand draws one card and is forced to
    /// stand (default; US / Macau standard).
    ///
    /// Since you can't hit after re-pairing, there's no opportunity to
    /// re-split.
    StandOnly,
    /// Hitting is allowed after an Ace split (some European casinos).
    ///
    /// Re-splitting on a re-paired A+A is controlled by `resplit`:
    /// - `true`: re-split up to `max_splits` like any other pair.
    /// - `false`: Aces are one-time-only (Macau / Vegas Strip standard,
    ///   re-split prohibited).
    HitAllowed { resplit: bool },
}

/// Maximum number of splits available from a single initial pair.
///
/// Limited at the type level to 1/2/3 (4+ has not been observed at real
/// casinos; add a variant if needed).
/// `One` = 1 split = up to 2 hands (Evolution Classic / FreeBet / Power /
/// Infinite). `Two` = 2 splits = up to 3 hands. `Three` = 3 splits = up
/// to 4 hands (US Common / Atlantic City).
///
/// **Forbidding splits (0 splits) is not modeled** (no real-casino
/// example; a separate variant could be added later for tests).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Default,
)]
pub enum MaxSplits {
    /// 1 split (up to 2 hands). Default.
    #[default]
    One,
    /// 2 splits (up to 3 hands).
    Two,
    /// 3 splits (up to 4 hands).
    Three,
}

impl MaxSplits {
    /// Returns the split cap as `usize`.
    #[must_use]
    pub const fn as_usize(self) -> usize {
        match self {
            Self::One => 1,
            Self::Two => 2,
            Self::Three => 3,
        }
    }

    /// Maximum number of hands (= `as_usize() + 1`).
    #[must_use]
    pub const fn max_hands(self) -> usize {
        self.as_usize() + 1
    }
}

/// Split-rule configuration.
///
/// Split is always enabled; no real casino disables it, so there is no
/// "split disabled" representation.
///
/// # Dead state (harmless)
///
/// The following combination does not affect EV computation:
///
/// - `ace_policy: HitAllowed { resplit: true }` + `max_splits:
///   MaxSplits::One`: with `max_splits=1` there is no chance to re-split,
///   so `resplit` is meaningless.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SplitConfig {
    /// Maximum splits from a single initial pair (1/2/3).
    pub max_splits: MaxSplits,
    /// Ace-pair-specific split rule (other pairs uniformly use
    /// `max_splits`).
    pub ace_policy: AceSplitPolicy,
    /// Restrict 10-value pair detection to same-`TenRank` pairs only.
    ///
    /// Default `false` (world standard: mixed pairs such as `[T, J]`
    /// are also splittable). `true` enables the "same-rank only"
    /// rule (Macau et al.), where `[T, J]` etc. are treated as
    /// `Hard(20)` and cannot be split.
    pub strict_ten_pairs: bool,
}

impl SplitConfig {
    /// Build a typical configuration.
    #[must_use]
    pub const fn new(max_splits: MaxSplits) -> Self {
        Self {
            max_splits,
            ace_policy: AceSplitPolicy::StandOnly,
            strict_ten_pairs: false,
        }
    }
}

impl Default for SplitConfig {
    fn default() -> Self {
        Self::new(MaxSplits::One)
    }
}

/// Blackjack game variant.
///
/// Variants are mutually exclusive: Power / Free Bet / Lightning /
/// Always6 cannot coexist. Each arm wraps the corresponding struct as a
/// newtype variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Variant {
    /// Classic BJ (standard rules).
    Standard(Standard),
    /// Infinite BJ: hit is forbidden when hard total >= `no_hit_hard_at`
    /// (typically 17). Evolution Infinite Blackjack is the canonical
    /// example.
    Infinite(Infinite),
    /// Power BJ: 9s and 10s removed from the deck; triple/quad-down
    /// allowed.
    Power(Power),
    /// Free Bet BJ: free double (9-11) + free split (non-10) + dealer
    /// 22 pushes.
    FreeBet(FreeBet),
    /// Lightning BJ: applies a multiplier earned in the prior round.
    /// Both regular wins and BJ wins are paid `multiplier × bet`.
    Lightning(Lightning),
    /// Always 6 BJ: dealer's initial card is fixed (dealt from outside
    /// the shoe).
    Always6(Always6),
}

/// Number of decks in play.
///
/// Constrained by the type to the 1/2/4/6/8 deck counts used at real
/// casinos (3/5/7 are rare or unused). Add a variant if needed.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Default,
)]
pub enum Decks {
    /// 1 deck (52 cards). Single Deck Classic / SDS etc.
    One,
    /// 2 decks (104 cards). Some pitch games.
    Two,
    /// 4 decks (208 cards). Smaller European casinos.
    Four,
    /// 6 decks (312 cards). Common at US Strip / Macau, Evolution Always6.
    Six,
    /// 8 decks (416 cards). Evolution Classic / Power / FreeBet /
    /// Infinite (standard).
    #[default]
    Eight,
}

impl Decks {
    /// `usize` form (used for card counts / deck initialization in EV
    /// computation).
    #[must_use]
    pub const fn as_usize(self) -> usize {
        match self {
            Self::One => 1,
            Self::Two => 2,
            Self::Four => 4,
            Self::Six => 6,
            Self::Eight => 8,
        }
    }
}

impl std::fmt::Display for Decks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.as_usize().fmt(f)
    }
}

/// Blackjack game-rule configuration.
///
/// Rust-idiomatic cohesive design:
/// - [`SplitConfig`] consolidates 3 split fields (max_splits +
///   ace_policy + strict_ten_pairs).
/// - [`DoubleConfig`] consolidates 3 double fields (range + after_split +
///   soft).
/// - 6-card Charlie on/off is `six_card_charlie: bool` (industry
///   standard, used by Evolution).
/// - [`PeekSurrenderConfig`] consolidates the 2 orthogonal peek +
///   surrender axes (`peek` + `surrender`).
///
/// # Payout design
///
/// - **BJ payout**: hard-coded as 3:2 (world standard). For
///   non-standard 6:5 / 2:1 etc., add a dedicated variant.
/// - **Regular win payout**: hard-coded as 1:1. Variants can override
///   in the EV-computation layer (e.g. Lightning's integer multipliers
///   or Always6's fractional payout).
/// - **Player BJ vs Dealer BJ**: always Push.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Rule {
    /// Number of decks (constrained to 1/2/4/6/8 at the type level).
    pub decks: Decks,
    /// Game variant.
    pub variant: Variant,
    /// Split rules (max_splits + ace_policy + strict_ten_pairs).
    pub split: SplitConfig,
    /// Double rules (range + after_split + soft_allowed).
    pub double: DoubleConfig,
    /// 6-card Charlie flag (`true` for Evolution Free Bet / Infinite /
    /// PP ONE).
    pub six_card_charlie: bool,
    /// Dealer peek (hole-card check) and surrender rules (orthogonal
    /// 2-axis struct).
    pub peek_surrender: PeekSurrenderConfig,
    /// `true` = dealer hits soft 17 (H17, US standard);
    /// `false` = dealer stands (S17, default).
    ///
    /// Hitting soft 18+ (H18 / H19) is expected to be handled by the
    /// variant layer (e.g. a future `Variant::DealerHitsSoft18`, not yet
    /// implemented).
    pub hit_soft_17: bool,
}

impl Default for Rule {
    fn default() -> Self {
        Rule {
            decks: Decks::Eight,
            variant: Variant::Standard(Standard),
            split: SplitConfig::default(),
            double: DoubleConfig::default(),
            six_card_charlie: false,
            peek_surrender: PeekSurrenderConfig::default(),
            hit_soft_17: false,
        }
    }
}

// ── Domain concept getters (primary API) ───────────────────────────────
//
// Flat-method accessors for blackjack-domain concepts. The sub-structs
// (`SplitConfig` / `DoubleConfig`) are implementation groupings; these
// getters are preferred for anything that involves nested method calls
// or `Option` handling. Plain field accesses (`split.strict_ten_pairs`,
// `double.range`, …) are fine via dot access.
impl Rule {
    /// Deck count as `usize` (for card counts / deck initialization).
    #[must_use]
    pub const fn deck_count(&self) -> usize {
        self.decks.as_usize()
    }

    /// Maximum number of splits from a single pair (1/2/3).
    #[must_use]
    pub const fn max_splits(&self) -> usize {
        self.split.max_splits.as_usize()
    }

    /// Whether Ace sub-hands can hit after split
    /// (`AceSplitPolicy::HitAllowed`).
    #[must_use]
    pub const fn hit_split_aces(&self) -> bool {
        matches!(self.split.ace_policy, AceSplitPolicy::HitAllowed { .. })
    }

    /// Whether Ace pairs may re-split (A1; `false` is the Macau / Vegas
    /// Strip standard). Returns the default `true` for the `StandOnly`
    /// dead area.
    #[must_use]
    pub const fn resplit_aces(&self) -> bool {
        match self.split.ace_policy {
            AceSplitPolicy::StandOnly => true,
            AceSplitPolicy::HitAllowed { resplit } => resplit,
        }
    }

    // NOTE: `multiplier_win()` and `blackjack_payout()` are intentionally
    // not exposed here. Variant-specific payout overrides belong in the
    // EV-computation layer (downstream `impl EvSolver` crates can add
    // them via their own extension trait on `Rule`).

    /// Hard-total no-hit threshold. `Some(17)` for `Variant::Infinite`;
    /// `None` otherwise.
    #[must_use]
    pub const fn no_hit_hard_at(&self) -> Option<usize> {
        match self.variant {
            Variant::Infinite(_) => Some(17),
            _ => None,
        }
    }

    /// Set `SplitConfig.max_splits`. Accepts 1/2/3 only. Other split
    /// fields (`ace_policy` / `strict_ten_pairs`) are kept.
    ///
    /// # Panics
    ///
    /// Panics if `n` is anything other than 1/2/3.
    pub fn set_max_splits(&mut self, n: usize) {
        self.split.max_splits = match n {
            1 => MaxSplits::One,
            2 => MaxSplits::Two,
            3 => MaxSplits::Three,
            _ => panic!("max_splits must be 1, 2, or 3, got {n}"),
        };
    }

    /// Toggle between `AceSplitPolicy::HitAllowed` and `StandOnly`.
    /// The current `resplit` is preserved when becoming `HitAllowed`
    /// (default `true`).
    pub fn set_hit_split_aces(&mut self, v: bool) {
        self.split.ace_policy = if v {
            AceSplitPolicy::HitAllowed { resplit: self.resplit_aces() }
        } else {
            AceSplitPolicy::StandOnly
        };
    }

    /// Rewrite `resplit` in `HitAllowed { resplit }`. No-op for
    /// `StandOnly` (dead state).
    pub fn set_resplit_aces(&mut self, v: bool) {
        if let AceSplitPolicy::HitAllowed { .. } = self.split.ace_policy {
            self.split.ace_policy = AceSplitPolicy::HitAllowed { resplit: v };
        }
    }

    /// Rewrite `DoubleConfig.after_split`.
    pub fn set_double_after_split(&mut self, v: bool) {
        self.double.after_split = v;
    }
}

/// Fluent builder for [`Rule`] instances.
#[derive(Debug, Clone)]
pub struct RuleBuilder {
    rule: Rule,
}

impl Default for RuleBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl RuleBuilder {
    /// Build a new builder with default settings.
    #[must_use]
    pub fn new() -> Self {
        RuleBuilder {
            rule: Rule::default(),
        }
    }

    /// Set the number of decks (1/2/4/6/8).
    #[must_use]
    pub fn decks(mut self, decks: Decks) -> Self {
        self.rule.decks = decks;
        self
    }

    /// Set the game variant.
    #[must_use]
    pub fn variant(mut self, variant: Variant) -> Self {
        self.rule.variant = variant;
        self
    }

    /// Set whether double is allowed after split (legacy
    /// `double_after_split`).
    #[must_use]
    pub fn double_after_split(mut self, double_after_split: bool) -> Self {
        self.rule.double.after_split = double_after_split;
        self
    }

    /// Set whether hits are allowed on split Aces (legacy
    /// `hit_split_aces`).
    ///
    /// Combined with `resplit_aces` to build `AceSplitPolicy`. `true`
    /// becomes `HitAllowed { resplit: <current> }`; `false` becomes
    /// `StandOnly`.
    #[must_use]
    pub fn hit_split_aces(mut self, hit_split_aces: bool) -> Self {
        self.rule.split.ace_policy = if hit_split_aces {
            AceSplitPolicy::HitAllowed { resplit: self.rule.resplit_aces() }
        } else {
            AceSplitPolicy::StandOnly
        };
        self
    }

    /// Enable 6-card Charlie (`true` for Evolution Free Bet / Infinite /
    /// PP ONE).
    #[must_use]
    pub fn six_card_charlie(mut self, six_card_charlie: bool) -> Self {
        self.rule.six_card_charlie = six_card_charlie;
        self
    }

    /// Set peek + surrender rules.
    #[must_use]
    pub fn peek_surrender(mut self, peek_surrender: PeekSurrenderConfig) -> Self {
        self.rule.peek_surrender = peek_surrender;
        self
    }

    /// Set peek only (surrender unchanged).
    #[must_use]
    pub fn peek(mut self, peek: Peek) -> Self {
        self.rule.peek_surrender.peek = peek;
        self
    }

    /// Set surrender only (peek unchanged).
    #[must_use]
    pub fn surrender(mut self, surrender: Surrender) -> Self {
        self.rule.peek_surrender.surrender = surrender;
        self
    }

    /// Set dealer soft-17 hit behavior.
    ///
    /// - `true`: H17 (hit soft 17; US standard).
    /// - `false`: S17 (stand on soft 17; default).
    ///
    /// Hitting soft 18+ (H18 / H19) is expected to be handled by the
    /// variant layer (needs a dedicated variant; not implemented).
    #[must_use]
    pub fn hit_soft_17(mut self, hit_soft_17: bool) -> Self {
        self.rule.hit_soft_17 = hit_soft_17;
        self
    }

    /// Set the entire split rule directly (new API).
    ///
    /// For finer control call `.max_splits()` / `.hit_split_aces()` /
    /// `.resplit_aces()` / `.strict_ten_pairs()` compat methods
    /// individually.
    #[must_use]
    pub fn split(mut self, split: SplitConfig) -> Self {
        self.rule.split = split;
        self
    }

    /// Set the maximum number of splits from a single initial pair.
    ///
    /// Only 1/2/3 are accepted (type-level constraint). `MaxSplits::N`
    /// → up to N splits → up to N+1 hands.
    #[must_use]
    pub fn max_splits(mut self, max_splits: MaxSplits) -> Self {
        self.rule.split.max_splits = max_splits;
        self
    }

    /// Set the entire double rule directly (new API).
    #[must_use]
    pub fn double(mut self, double: DoubleConfig) -> Self {
        self.rule.double = double;
        self
    }

    /// Set the double-down total constraint (legacy `double_on`).
    #[must_use]
    pub fn double_on(mut self, double_on: DoubleRange) -> Self {
        self.rule.double.range = double_on;
        self
    }


    /// Restrict 10-value pair split detection to same-`TenRank` pairs
    /// only.
    ///
    /// Default `false` (world standard: mixed `TenRank` pairs are also
    /// splittable). With `true`, mixed `TenRank` pairs like `[T, J]`
    /// are treated as `Hard(20)` and cannot be split. Same-rank
    /// 10-value pairs (TT / JJ / QQ / KK) remain splittable.
    #[must_use]
    pub fn strict_ten_pairs(mut self, strict_ten_pairs: bool) -> Self {
        self.rule.split.strict_ten_pairs = strict_ten_pairs;
        self
    }

    /// Set whether Ace pairs may be re-split (independent of other
    /// pairs; legacy `resplit_aces`).
    ///
    /// No-op when `hit_split_aces = false` (default), since Ace
    /// sub-hands are forced to stand and there's no opportunity to
    /// re-split.
    #[must_use]
    pub fn resplit_aces(mut self, resplit_aces: bool) -> Self {
        if let AceSplitPolicy::HitAllowed { ref mut resplit } = self.rule.split.ace_policy {
            *resplit = resplit_aces;
        }
        // For StandOnly, resplit_aces is dead — ignored.
        self
    }

    /// Set whether double is allowed on soft hands (A3, legacy
    /// `double_soft`).
    ///
    /// Default `true`: soft double allowed (US / Evolution standard).
    /// `false`: hard-only double (standard in some European / Australian
    /// rules).
    #[must_use]
    pub fn double_soft(mut self, double_soft: bool) -> Self {
        self.rule.double.soft_allowed = double_soft;
        self
    }

    /// Set the dealer-upcard scope for surrender (A4/A5).
    ///
    /// Default [`SurrenderScope::All`] (surrender on any upcard).
    /// Rewrites the scope embedded in the current `surrender`. No-op
    /// when surrender is disabled (`Surrender::None` /
    /// `OriginalBetOnly`).
    #[must_use]
    pub fn surrender_scope(mut self, scope: SurrenderScope) -> Self {
        self.rule.peek_surrender.surrender = match self.rule.peek_surrender.surrender {
            Surrender::Early(_) => Surrender::Early(scope),
            Surrender::Late(_) => Surrender::Late(scope),
            other => other,  // None / OriginalBetOnly take no scope.
        };
        self
    }

    /// Disable hits when hard total >= n.
    ///
    /// Currently only supports switching into `Variant::Infinite` (fixed
    /// at 17). `None` resets to Standard; `Some(17)` switches to
    /// Infinite. Values other than 17 panic (no other no_hit_hard_at
    /// variant is known beyond Evolution).
    ///
    /// # Panics
    ///
    /// Panics if `Some(n)` with `n != 17`.
    #[must_use]
    pub fn no_hit_hard_at(mut self, no_hit_hard_at: Option<usize>) -> Self {
        match no_hit_hard_at {
            Some(17) => {
                self.rule.variant = Variant::Infinite(Infinite);
            }
            Some(n) => panic!("no_hit_hard_at must be 17 (Evolution Infinite), got {n}"),
            None => {
                if matches!(self.rule.variant, Variant::Infinite(_)) {
                    self.rule.variant = Variant::Standard(Standard);
                }
            }
        }
        self
    }

    /// Build a [`Rule`] from the builder.
    #[must_use]
    pub fn build(self) -> Rule {
        self.rule
    }
}

impl Rule {
    /// Create a new [`RuleBuilder`].
    #[must_use]
    pub fn builder() -> RuleBuilder {
        RuleBuilder::new()
    }

    /// Evolution Gaming Free Bet blackjack rule.
    #[must_use]
    pub fn evolution_free_bet() -> Rule {
        Rule {
            variant: Variant::FreeBet(FreeBet),
            six_card_charlie: true,
            ..Self::default()
        }
    }

    /// Evolution Gaming Infinite blackjack rule.
    ///
    /// `Variant::Infinite` carries a fixed hard-17 stop (Evolution spec).
    #[must_use]
    pub fn evolution_infinite() -> Rule {
        Rule {
            variant: Variant::Infinite(Infinite),
            six_card_charlie: true,
            ..Self::default()
        }
    }

    /// Evolution Gaming Power blackjack rule.
    #[must_use]
    pub fn evolution_power() -> Rule {
        Rule {
            variant: Variant::Power(Power),
            double: DoubleConfig {
                after_split: true,
                ..DoubleConfig::default()
            },
            // In Power, 9 and 10 are removed from the deck; peek on
            // J/Q/K and Ace.
            peek_surrender: PeekSurrenderConfig::new(Peek::Always, Surrender::None),
            ..Self::default()
        }
    }

    /// Evolution Gaming Always 6 blackjack rule.
    ///
    /// The dealer's initial card is always 6 (dealt from outside the
    /// shoe). The 0.61:1 win payout is carried on the variant
    /// (`Always6::win_payout`); `Rule::payouts.win` stays at the default
    /// (1:1). BJ payout stays at 3:2. 6 decks.
    #[must_use]
    pub fn evolution_always6() -> Rule {
        Rule {
            decks: Decks::Six,
            variant: Variant::Always6(Always6::evolution()),
            ..Self::default()
        }
    }

    /// Pragmatic Play blackjack rule.
    ///
    /// Same deck and payout structure as Evolution Classic, but allows
    /// double after split (except after split Aces).
    #[must_use]
    pub fn pragmatic_play_blackjack() -> Rule {
        Rule {
            double: DoubleConfig {
                after_split: true,
                ..DoubleConfig::default()
            },
            ..Self::default()
        }
    }

    /// Pragmatic Play ONE blackjack rule.
    ///
    /// Pragmatic Play standard blackjack with 6-card Charlie added.
    #[must_use]
    pub fn pragmatic_play_blackjack_one() -> Rule {
        Rule {
            double: DoubleConfig {
                after_split: true,
                ..DoubleConfig::default()
            },
            six_card_charlie: true,
            ..Self::default()
        }
    }

    /// Single-deck standard rule: 1 deck, S17, Full Peek, no DAS, 3:2.
    ///
    /// Matches the conditions for Griffin's 1-deck EOR table.
    #[must_use]
    pub fn single_deck_standard() -> Rule {
        Rule {
            decks: Decks::One,
            peek_surrender: PeekSurrenderConfig::new(Peek::Always, Surrender::None),
            ..Self::default()
        }
    }

    /// Macau standard rule (per Wizard of Macau 2024): 6 decks, S17,
    /// Ace Peek, Late Surrender (All), **Double Any**, DAS,
    /// max_splits=3, 3:2.
    ///
    /// The standard used at Venetian / Wynn Palace / Galaxy / MGM Cotai /
    /// Sands. Key features:
    /// - 6 decks (some casinos use 5/8 but 6 is standard).
    /// - S17 (dealer stands on all 17).
    /// - Peek::AceOnly + Late Surrender (all upcards).
    /// - Double Any (any 2 cards, like Asian online).
    /// - DAS allowed, resplit aces not (default `StandOnly`, Macau
    ///   standard).
    /// - max_splits=3 (4 hands).
    ///
    /// Note: `Only10To11`-style double constraints are specific to
    /// certain Macau casinos (e.g. Pharaoh's Palace) and are not the
    /// regional standard.
    #[must_use]
    pub fn macau_standard() -> Rule {
        Rule {
            decks: Decks::Six,
            double: DoubleConfig {
                range: DoubleRange::Any,
                after_split: true,
                soft_allowed: true,
            },
            peek_surrender: PeekSurrenderConfig::new(
                Peek::AceOnly,
                Surrender::Late(SurrenderScope::All),
            ),
            split: SplitConfig::new(MaxSplits::Three),
            ..Self::default()
        }
    }

    /// Japanese standard rule (amusement casinos): 6 decks, S17,
    /// **No Peek (NHC)**, **Early Surrender (All)**, DAS, Any double,
    /// max_splits=3, 3:2.
    ///
    /// The common rule used by amusement casinos in Japan. Key features:
    /// - **`Peek::None` (NHC)**: dealer's second card is dealt after all
    ///   player actions complete.
    /// - **`Surrender::Early(All)`**: early surrender allowed on every
    ///   dealer upcard (player can surrender before the dealer BJ check
    ///   — consistent with NHC).
    /// - S17 / DAS / Any double / charlie=None.
    ///
    /// **Note**: some real-world venues use `strict_ten_pairs=true`
    /// (same-rank-only split), but for ML training purposes the V10
    /// pair split is never optimal, so `strict_ten_pairs=false` is
    /// sufficient (feature vector aggregates T+J+Q+K into `v10_total`,
    /// so the distinction is invisible at the ONNX input layer).
    #[must_use]
    pub fn japanese_standard() -> Rule {
        Rule {
            decks: Decks::Six,
            double: DoubleConfig {
                after_split: true,
                ..DoubleConfig::default()
            },
            peek_surrender: PeekSurrenderConfig::new(
                Peek::None,
                Surrender::Early(SurrenderScope::All),
            ),
            split: SplitConfig::new(MaxSplits::Three),
            ..Self::default()
        }
    }

    /// European standard rule (ENHC family): 6 decks, S17, **No Peek**,
    /// **Late Surrender (Ace only)**, **DoubleRange::Only9To11**, DAS,
    /// max_splits=2, 3:2.
    ///
    /// A representative ENHC (European No Hole Card) rule used in
    /// continental Europe (Germany / France / Italy / Spain etc.). Key
    /// features:
    /// - **`NoPeek` + `Early`-like surrender**: dealer has no hole card;
    ///   surrender available before the dealer BJ check (Early-style
    ///   surrender against Ace upcard only).
    /// - **`DoubleRange::Only9To11`**: hard 9/10/11 double only, like
    ///   the Reno rule.
    /// - S17, DAS, max_splits=2.
    /// - 3:2 payout.
    ///
    /// Note: actual European rules vary by casino (especially surrender
    /// / double / decks). This preset is the "most conservative" ENHC
    /// configuration.
    #[must_use]
    pub fn european_standard() -> Rule {
        Rule {
            decks: Decks::Six,
            double: DoubleConfig {
                range: DoubleRange::Only9To11,
                after_split: true,
                soft_allowed: true,
            },
            peek_surrender: PeekSurrenderConfig::new(
                Peek::None,
                Surrender::Early(SurrenderScope::AceOnly),
            ),
            split: SplitConfig::new(MaxSplits::Two),
            ..Self::default()
        }
    }

    /// Las Vegas Strip high-limit rule (S17 family): 6 decks, **S17**,
    /// Full Peek, DAS, Late Surrender (any upcard), 3:2, `max_splits=3`.
    ///
    /// The typical "best return in Vegas" configuration used at Bellagio
    /// high limit / Wynn high limit / Aria 6-deck / Cosmopolitan etc.
    /// Equivalent to `us_classic` (alias).
    #[must_use]
    pub fn vegas_strip_s17() -> Rule {
        Rule {
            decks: Decks::Six,
            double: DoubleConfig {
                after_split: true,
                ..DoubleConfig::default()
            },
            peek_surrender: PeekSurrenderConfig::new(
                Peek::Always,
                Surrender::Late(SurrenderScope::All),
            ),
            split: SplitConfig::new(MaxSplits::Three),
            ..Self::default()
        }
    }

    /// Las Vegas Strip low/mid-limit rule (H17 family): 6 decks, **H17**,
    /// Full Peek, DAS, Late Surrender (any upcard), 3:2, `max_splits=3`.
    ///
    /// The most widespread Strip configuration, used at Bellagio low
    /// limit / Aria $25 tables etc. Roughly +0.20% HE compared to S17
    /// (player-unfavorable).
    #[must_use]
    pub fn vegas_strip_h17() -> Rule {
        Rule {
            decks: Decks::Six,
            hit_soft_17: true,
            double: DoubleConfig {
                after_split: true,
                ..DoubleConfig::default()
            },
            peek_surrender: PeekSurrenderConfig::new(
                Peek::Always,
                Surrender::Late(SurrenderScope::All),
            ),
            split: SplitConfig::new(MaxSplits::Three),
            ..Self::default()
        }
    }

    /// Las Vegas Double Deck rule: 2 decks, **H17**, Full Peek, **No
    /// DAS**, **No Surrender**, 3:2, `max_splits=3`.
    ///
    /// The configuration used at Caesars Palace / Wynn / Aria 2-deck
    /// high-limit tables. Fewer decks favor counting, but the absence
    /// of surrender / DAS actually lowers the basic-strategy EV
    /// compared to 6-deck rules.
    #[must_use]
    pub fn vegas_double_deck() -> Rule {
        Rule {
            decks: Decks::Two,
            hit_soft_17: true,
            peek_surrender: PeekSurrenderConfig::new(Peek::Always, Surrender::None),
            split: SplitConfig::new(MaxSplits::Three),
            ..Self::default()
        }
    }

    /// Atlantic City standard rule (Borgata 8D mainstream): 8 decks,
    /// **H17**, Full Peek, **No Surrender**, **No Resplit Aces**, DAS,
    /// Double Any, max_splits=3, 3:2.
    ///
    /// The 8-deck $5/$10 standard used at Borgata / Caesars AC / Hard
    /// Rock AC. AC-specific: "no surrender or re-splitting aces anywhere
    /// in town" (2025). The 6-deck high-limit version adds S17 + Late
    /// Surrender (equivalent to vegas_strip_s17).
    #[must_use]
    pub fn atlantic_city() -> Rule {
        Rule {
            decks: Decks::Eight,
            hit_soft_17: true,
            double: DoubleConfig {
                range: DoubleRange::Any,
                after_split: true,
                soft_allowed: true,
            },
            peek_surrender: PeekSurrenderConfig::new(Peek::Always, Surrender::None),
            split: SplitConfig::new(MaxSplits::Three),
            ..Self::default()
        }
    }

    /// Singapore Resorts World Sentosa (RWS) rule: 6 decks, S17, **No
    /// Peek (ENHC)**, **Early Surrender on 10 only**, **Double 9-11
    /// only**, DAS, **`max_splits=1`**, 3:2.
    ///
    /// One of the most restrictive presets in Asia. Based on the GRA
    /// Singapore official game rule:
    /// - **`Surrender::Early(TenOnly)`** (= "ES10"): early surrender
    ///   allowed only against a dealer 10 upcard.
    /// - **`max_splits=1`** ("split once only"): one pair → only 2 hands.
    /// - **Ace split = 1 card only** (default `StandOnly`).
    /// - **`Only9To11` double** (D9-11).
    /// - ENHC (no hole card).
    #[must_use]
    pub fn singapore_rws() -> Rule {
        Rule {
            decks: Decks::Six,
            double: DoubleConfig {
                range: DoubleRange::Only9To11,
                after_split: true,
                soft_allowed: true,
            },
            peek_surrender: PeekSurrenderConfig::new(
                Peek::None,
                Surrender::Early(SurrenderScope::TenOnly),
            ),
            split: SplitConfig::new(MaxSplits::One),
            ..Self::default()
        }
    }

    /// UK ENHC rule (Hippodrome London etc.): 6 decks, S17, **No Peek
    /// (ENHC)**, **No Surrender**, DAS, Double Any, **unlimited splits
    /// including resplit aces**, 3:2.
    ///
    /// The widely adopted configuration at major UK casinos. From
    /// Wizard of Odds "UK rules": 6 decks, double any, DAS, S17, ENHC,
    /// unlimited resplits including aces, no surrender. This preset
    /// expresses it as `max_splits=3` (implementation cap) +
    /// `AceSplitPolicy::HitAllowed { resplit: true }`.
    #[must_use]
    pub fn uk_enhc_standard() -> Rule {
        Rule {
            decks: Decks::Six,
            double: DoubleConfig {
                range: DoubleRange::Any,
                after_split: true,
                soft_allowed: true,
            },
            peek_surrender: PeekSurrenderConfig::new(Peek::None, Surrender::None),
            split: SplitConfig {
                max_splits: MaxSplits::Three,
                ace_policy: AceSplitPolicy::HitAllowed { resplit: true },
                strict_ten_pairs: false,
            },
            ..Self::default()
        }
    }

    /// Evolution Gaming Lightning BJ rule (uniform multiplier across all
    /// categories).
    ///
    /// Applies the `multiplier` earned in the prior round to the
    /// current round. Both regular wins and BJ wins pay
    /// `multiplier × bet` (equivalent to
    /// `LightningMultipliers::uniform(multiplier)`).
    #[must_use]
    pub fn evolution_lightning_with_multiplier(multiplier: usize) -> Rule {
        Self::evolution_lightning_with_multipliers(LightningMultipliers::uniform(multiplier))
    }

    /// Evolution Gaming Lightning BJ rule (per-total-category
    /// multipliers).
    ///
    /// Official spec: independent multipliers per winning player total
    /// (≤17 / 18 / 19 / 20 / 21 / BJ). See [`LightningMultipliers`].
    #[must_use]
    pub fn evolution_lightning_with_multipliers(multipliers: LightningMultipliers) -> Rule {
        Rule {
            variant: Variant::Lightning(Lightning { multipliers }),
            ..Self::default()
        }
    }
}

// ── Rule predicate API ────────────────────────────────────────────────
//
// The `can_*` methods take a **card list** in a shape that's easy to
// call from UI or FFI consumers. The internal `can_*_state` helpers
// take [`HandState`](blackjack_evaluator::HandState) directly so EV
// solvers can reuse the same logic without recomputing it.
impl Rule {
    /// Whether split is allowed for the given hand and current split
    /// count.
    ///
    /// `split_count` is the number of splits **already performed**
    /// (0 for the initial pair). Conditions: must be a Pair +
    /// `split_count < max_splits` + (Ace pair requires `resplit_aces`
    /// or the initial split). With `strict_ten_pairs` enabled,
    /// `[T, J]` etc. are not considered a Pair.
    #[must_use]
    pub fn can_split(&self, player_cards: &[blackjack_evaluator::Card], split_count: usize) -> bool {
        use blackjack_evaluator::HandState;
        let hand = if self.split.strict_ten_pairs {
            HandState::from_cards_strict(player_cards)
        } else {
            HandState::from_cards(player_cards)
        };
        self.can_split_state(&hand, split_count)
    }

    /// `HandState`-based split predicate (internal, reused by EV
    /// computation).
    #[must_use]
    pub(crate) fn can_split_state(&self, hand: &blackjack_evaluator::HandState, split_count: usize) -> bool {
        let blackjack_evaluator::HandState::Pair(player_card) = hand else {
            return false;
        };
        if split_count >= self.max_splits() {
            return false;
        }
        if *player_card == blackjack_evaluator::Card::Ace && split_count >= 1 && !self.resplit_aces() {
            return false;
        }
        true
    }

    /// Whether hit is allowed on the given hand.
    ///
    /// `was_split_aces` indicates "the current hand was split from an
    /// Ace pair". Disallowed for 21 / BJ / Burst; disallowed when
    /// `no_hit_hard_at` (Infinite rule) caps the hard total; disallowed
    /// for split Aces when `!hit_split_aces`.
    #[must_use]
    pub fn can_hit(&self, player_cards: &[blackjack_evaluator::Card], was_split_aces: bool) -> bool {
        if was_split_aces && !self.hit_split_aces() {
            return false;
        }
        self.can_hit_state(&blackjack_evaluator::HandState::from_cards(player_cards))
    }

    /// `HandState`-based hit predicate (internal, reused by EV
    /// computation). The `was_split_aces` constraint is checked
    /// separately by the caller.
    #[must_use]
    pub(crate) fn can_hit_state(&self, hand: &blackjack_evaluator::HandState) -> bool {
        use blackjack_evaluator::{HandScore, HandState};
        if hand.is_21() || hand.is_blackjack() || hand.is_burst() {
            return false;
        }
        if let Some(threshold) = self.no_hit_hard_at()
            && let HandState::Hard(HandScore::Value(n)) = hand
            && *n >= threshold
        {
            return false;
        }
        true
    }

    /// Whether double is allowed for the given hand + split count.
    ///
    /// Only on the first 2 cards; disallowed after a split when
    /// `!double_after_split`; disallowed on soft hands when
    /// `!double_soft`; respects the `double_on` total constraint.
    #[must_use]
    pub fn can_double(&self, player_cards: &[blackjack_evaluator::Card], split_count: usize) -> bool {
        if split_count > 0 && !self.double.after_split {
            return false;
        }
        let hand = blackjack_evaluator::HandState::from_cards(player_cards);
        self.can_double_state(&hand, player_cards.len())
    }

    /// `HandState`-based double predicate (internal, reused by EV
    /// computation). The `double_after_split` constraint is checked
    /// separately by the caller (`compute_sub_hand_optimal`).
    #[must_use]
    pub(crate) fn can_double_state(&self, hand: &blackjack_evaluator::HandState, card_count: usize) -> bool {
        use blackjack_evaluator::{HandScore, HandState};
        if card_count != 2 {
            return false;
        }
        if hand.is_21() || hand.is_blackjack() || hand.is_burst() {
            return false;
        }
        if !self.double.soft_allowed && matches!(hand, HandState::Soft(_)) {
            return false;
        }
        let total = HandScore::from(hand);
        match self.double.range {
            DoubleRange::Any => true,
            DoubleRange::Only9To11 => matches!(total, HandScore::Value(9..=11)),
            DoubleRange::Only10To11 => matches!(total, HandScore::Value(10..=11)),
            DoubleRange::Only11 => matches!(total, HandScore::Value(11)),
        }
    }

    /// Whether surrender is allowed for the given hand + dealer upcard.
    ///
    /// Only on the first 2 cards; the `surrender_scope` must allow this
    /// upcard; `peek_surrender` must offer surrender (Late / Early; OBO
    /// not allowed).
    #[must_use]
    pub fn can_surrender(
        &self,
        player_cards: &[blackjack_evaluator::Card],
        dealer_card: blackjack_evaluator::Card,
    ) -> bool {
        self.surrender_offered(player_cards.len(), dealer_card)
    }

    /// `card_count + dealer_card`-based surrender predicate (internal,
    /// reused by EV computation).
    #[must_use]
    pub(crate) fn surrender_offered(&self, card_count: usize, dealer_card: blackjack_evaluator::Card) -> bool {
        if card_count != 2 {
            return false;
        }
        let Some(scope) = self.surrender_scope() else {
            return false;
        };
        scope.allows(dealer_card)
    }

    /// Initial deck (shoe starting state) for this rule.
    ///
    /// Deck count comes from `self.decks`; variant-specific card removal
    /// (Power removes 9/10) is applied based on `self.variant`. Lets
    /// callers like RoundEv or examples avoid duplicating
    /// `Deck::new(rule.decks.as_usize())`.
    #[must_use]
    pub fn initial_deck(&self) -> blackjack_evaluator::Deck {
        let n = self.decks.as_usize();
        match self.variant {
            Variant::Power(_) => blackjack_evaluator::Deck::new_without_9_t(n),
            _ => blackjack_evaluator::Deck::new(n),
        }
    }

    /// Returns the scope when surrender is offered.
    ///
    /// Only `Early(scope)` / `Late(scope)` carry a scope. `None` /
    /// `OriginalBetOnly` have no scope concept and return `None`.
    #[must_use]
    pub const fn surrender_scope(&self) -> Option<SurrenderScope> {
        self.peek_surrender.surrender.scope()
    }

    /// Whether insurance is available against the given dealer upcard.
    ///
    /// Current behavior: only `true` for an Ace upcard (world standard).
    /// Even with 10-value peek, insurance is normally Ace-only. Extend
    /// in the future if a rule needs to suppress it.
    #[must_use]
    pub fn can_take_insurance(&self, dealer_card: blackjack_evaluator::Card) -> bool {
        dealer_card == blackjack_evaluator::Card::Ace
    }

    // `blackjack_payout()` removed from the public crate (see note above multiplier_win).
}

#[cfg(test)]
mod rule_checks_tests {
    use super::*;
    use blackjack_evaluator::{Card, TenRank};

    fn classic() -> Rule {
        Rule::default()
    }

    // ── can_split ────────────────────────────────────────────────────────

    #[test]
    fn split_pair_initial_allowed() {
        assert!(classic().can_split(&[Card::V8, Card::V8], 0));
    }

    #[test]
    fn split_non_pair_rejected() {
        assert!(!classic().can_split(&[Card::V8, Card::V9], 0));
    }

    #[test]
    fn split_at_max_splits_rejected() {
        let rule = RuleBuilder::new().max_splits(MaxSplits::Three).build();
        assert!(rule.can_split(&[Card::V8, Card::V8], 2));
        assert!(!rule.can_split(&[Card::V8, Card::V8], 3));
    }

    #[test]
    fn split_aces_resplit_disabled() {
        // `resplit_aces` is only meaningful when `hit_split_aces=true`
        // (AceSplitPolicy::HitAllowed). Under StandOnly the resplit
        // setting is dead.
        let rule = RuleBuilder::new()
            .max_splits(MaxSplits::Three)
            .hit_split_aces(true)
            .resplit_aces(false)
            .build();
        assert!(rule.can_split(&[Card::Ace, Card::Ace], 0));
        assert!(!rule.can_split(&[Card::Ace, Card::Ace], 1));
        // Other pairs are unaffected.
        assert!(rule.can_split(&[Card::V8, Card::V8], 1));
    }

    #[test]
    fn split_ten_pairs_strict_rejects_mixed_rank() {
        let rule = RuleBuilder::new().max_splits(MaxSplits::Three).strict_ten_pairs(true).build();
        assert!(!rule.can_split(&[Card::V10(TenRank::T), Card::V10(TenRank::J)], 0));
        assert!(rule.can_split(&[Card::V10(TenRank::T), Card::V10(TenRank::T)], 0));
    }

    #[test]
    fn split_ten_pairs_default_allows_mixed_rank() {
        let rule = RuleBuilder::new().max_splits(MaxSplits::Three).build();
        assert!(rule.can_split(&[Card::V10(TenRank::T), Card::V10(TenRank::J)], 0));
    }

    // ── can_hit ──────────────────────────────────────────────────────────

    #[test]
    fn hit_normal_hand_allowed() {
        assert!(classic().can_hit(&[Card::V5, Card::V6], false));
    }

    #[test]
    fn hit_21_rejected() {
        assert!(!classic().can_hit(&[Card::V10(TenRank::T), Card::V5, Card::V6], false));
    }

    #[test]
    fn hit_blackjack_rejected() {
        assert!(!classic().can_hit(&[Card::Ace, Card::V10(TenRank::T)], false));
    }

    #[test]
    fn hit_burst_rejected() {
        assert!(!classic().can_hit(&[Card::V10(TenRank::T), Card::V10(TenRank::J), Card::V5], false));
    }

    #[test]
    fn hit_split_aces_blocked_when_disabled() {
        let rule = RuleBuilder::new().hit_split_aces(false).build();
        // [Ace, V5] = Soft 16; cannot hit when was_split_aces=true.
        assert!(!rule.can_hit(&[Card::Ace, Card::V5], true));
        // Regular split with was_split_aces=false is OK.
        assert!(rule.can_hit(&[Card::Ace, Card::V5], false));
    }

    #[test]
    fn hit_split_aces_allowed_when_enabled() {
        let rule = RuleBuilder::new().hit_split_aces(true).build();
        assert!(rule.can_hit(&[Card::Ace, Card::V5], true));
    }

    #[test]
    fn hit_no_hit_hard_at_blocks_high_hard() {
        let rule = RuleBuilder::new().no_hit_hard_at(Some(17)).build();
        // Cannot hit on Hard 17.
        assert!(!rule.can_hit(&[Card::V10(TenRank::T), Card::V7], false));
        // OK on Hard 16.
        assert!(rule.can_hit(&[Card::V10(TenRank::T), Card::V6], false));
        // Soft 17 (Ace+6) is not affected by the hard threshold.
        assert!(rule.can_hit(&[Card::Ace, Card::V6], false));
    }

    // ── can_double ────────────────────────────────────────────────────────

    #[test]
    fn double_2_cards_any_total_allowed_default() {
        assert!(classic().can_double(&[Card::V5, Card::V6], 0));
        assert!(classic().can_double(&[Card::V2, Card::V3], 0));
    }

    #[test]
    fn double_3_cards_rejected() {
        assert!(!classic().can_double(&[Card::V2, Card::V3, Card::V4], 0));
    }

    #[test]
    fn double_after_split_disabled_blocks_post_split() {
        let rule = RuleBuilder::new().double_after_split(false).build();
        assert!(rule.can_double(&[Card::V5, Card::V6], 0));
        assert!(!rule.can_double(&[Card::V5, Card::V6], 1));
    }

    #[test]
    fn double_after_split_enabled_allows_post_split() {
        let rule = RuleBuilder::new().double_after_split(true).build();
        assert!(rule.can_double(&[Card::V5, Card::V6], 1));
    }

    #[test]
    fn double_soft_disabled_blocks_soft() {
        let rule = RuleBuilder::new().double_soft(false).build();
        // Soft 17 = [A, 6]
        assert!(!rule.can_double(&[Card::Ace, Card::V6], 0));
        // Hard 11 = [5, 6] is OK.
        assert!(rule.can_double(&[Card::V5, Card::V6], 0));
    }

    #[test]
    fn double_on_only_9_to_11() {
        let rule = RuleBuilder::new().double_on(DoubleRange::Only9To11).build();
        assert!(rule.can_double(&[Card::V4, Card::V5], 0)); // 9
        assert!(rule.can_double(&[Card::V5, Card::V6], 0)); // 11
        assert!(!rule.can_double(&[Card::V4, Card::V4], 0)); // 8
        assert!(!rule.can_double(&[Card::V6, Card::V6], 0)); // 12
    }

    #[test]
    fn double_on_only_11() {
        let rule = RuleBuilder::new().double_on(DoubleRange::Only11).build();
        assert!(rule.can_double(&[Card::V5, Card::V6], 0)); // 11
        assert!(!rule.can_double(&[Card::V5, Card::V5], 0)); // 10
    }

    #[test]
    fn double_blackjack_rejected() {
        assert!(!classic().can_double(&[Card::Ace, Card::V10(TenRank::T)], 0));
    }

    // ── can_surrender ────────────────────────────────────────────────────

    #[test]
    fn surrender_classic_default_disabled() {
        // Evolution Classic is Surrender::None.
        assert!(!classic().can_surrender(&[Card::V10(TenRank::T), Card::V6], Card::Ace));
    }

    #[test]
    fn surrender_late_with_peek_allows_late() {
        let rule = RuleBuilder::new()
            .peek_surrender(PeekSurrenderConfig::new(Peek::Always, Surrender::Late(SurrenderScope::All)))
            .build();
        assert!(rule.can_surrender(&[Card::V10(TenRank::T), Card::V6], Card::Ace));
        assert!(rule.can_surrender(&[Card::V10(TenRank::T), Card::V6], Card::V10(TenRank::T)));
    }

    #[test]
    fn surrender_3_cards_rejected() {
        let rule = RuleBuilder::new()
            .peek_surrender(PeekSurrenderConfig::new(Peek::Always, Surrender::Late(SurrenderScope::All)))
            .build();
        assert!(!rule.can_surrender(&[Card::V5, Card::V5, Card::V5], Card::Ace));
    }

    #[test]
    fn surrender_scope_ace_only() {
        let rule = RuleBuilder::new()
            .peek_surrender(PeekSurrenderConfig::new(Peek::Always, Surrender::Late(SurrenderScope::All)))
            .surrender_scope(SurrenderScope::AceOnly)
            .build();
        assert!(rule.can_surrender(&[Card::V10(TenRank::T), Card::V6], Card::Ace));
        assert!(!rule.can_surrender(&[Card::V10(TenRank::T), Card::V6], Card::V10(TenRank::T)));
    }

    #[test]
    fn surrender_no_peek_early_allowed() {
        let rule = RuleBuilder::new()
            .peek_surrender(PeekSurrenderConfig::new(Peek::None, Surrender::Early(SurrenderScope::All)))
            .build();
        assert!(rule.can_surrender(&[Card::V10(TenRank::T), Card::V6], Card::Ace));
    }

    #[test]
    fn surrender_no_peek_none_disabled() {
        let rule = RuleBuilder::new()
            .peek_surrender(PeekSurrenderConfig::new(Peek::None, Surrender::None))
            .build();
        assert!(!rule.can_surrender(&[Card::V10(TenRank::T), Card::V6], Card::Ace));
    }

    // ── can_take_insurance ───────────────────────────────────────────────

    #[test]
    fn insurance_only_when_dealer_ace() {
        let rule = classic();
        assert!(rule.can_take_insurance(Card::Ace));
        assert!(!rule.can_take_insurance(Card::V10(TenRank::T)));
        assert!(!rule.can_take_insurance(Card::V6));
    }

    // blackjack_payout / multiplier_win tests intentionally absent —
    // those methods are not part of the public API (see note in `impl Rule`).
}

#[cfg(test)]
mod hit_soft_17_tests {
    use super::*;

    #[test]
    fn rule_builder_hit_soft_17_bool() {
        let r_true = RuleBuilder::new().hit_soft_17(true).build();
        assert!(r_true.hit_soft_17);
        let r_false = RuleBuilder::new().hit_soft_17(false).build();
        assert!(!r_false.hit_soft_17);
    }

    #[test]
    fn default_rule_is_s17() {
        assert!(!Rule::default().hit_soft_17);
    }

    #[test]
    fn vegas_strip_h17_is_h17() {
        assert!(Rule::vegas_strip_h17().hit_soft_17);
    }
}
