# blackjack-counting-calculator

[![License: AGPL v3](https://img.shields.io/badge/License-AGPL_v3-blue.svg)](https://www.gnu.org/licenses/agpl-3.0)
[![Crates.io](https://img.shields.io/crates/v/blackjack-solver.svg)](https://crates.io/crates/blackjack-solver)
[![Rust](https://img.shields.io/badge/rust-1.94+-orange.svg)](https://www.rust-lang.org)

Rust crates for **exact blackjack expected value (EV) computation**.
Powers [evsolver.app](https://evsolver.app) — a free EV calculator
covering 13 rule variants (Free Bet, Lightning, Power, Always 6,
Vegas Strip, Macau, Pragmatic Play, …).

## Crates

| Crate | Purpose |
|---|---|
| [`blackjack-evaluator`](crates/blackjack-evaluator) | Pure data types — `Card`, `Deck`, `Hand`, `HandState`, `HandScore` |
| [`blackjack-solver`](crates/blackjack-solver) | `EvSolver` trait + `Rule` / `Variant` types + naive rational reference impl |

Both crates are licensed **AGPL-3.0-or-later** (see [LICENSE](LICENSE)).
See [License & SaaS section](#license--saas) for what AGPL means for you.

## What this project is

A type-safe, exact-arithmetic blackjack analysis kit:

- **`EvSolver` trait** — pluggable EV computation backend with per-action
  methods (`ev`, `ev_stand`, `ev_hit`, `ev_double`, `ev_split`,
  `ev_surrender`). Write your own optimized solver by implementing this
  trait.
- **`EvResult = Ratio<BigInt>`** — exact rational arithmetic, zero
  floating point error.
- **`Rule` builder** — every published variant
  (`Rule::vegas_strip_s17()`, `Rule::macau_standard()`,
  `Rule::evolution_free_bet()`, `Rule::evolution_lightning_with_multiplier(N)`,
  …) plus a custom `RuleBuilder`.
- **`NaiveSolver`** — bundled reference implementation. All trait methods
  are implemented for the `Standard` variant via exact rational
  arithmetic: dealer distribution with peek conditioning, recursive hit
  subtree, double, split (naive independent sub-hand model), surrender,
  and `round_ev` enumeration. Correct but slow (multi-deck `round_ev`
  takes minutes); write your own `impl EvSolver` for production speed
  and variant-specific rules (Free Bet, Lightning, Power, Always 6,
  Infinite).

## What this project is NOT

This is **not** a gambling tool, casino software, or strategy that
guarantees winnings. It's an analytical library for game-theoretic study
of blackjack variants. House edge / RTP numbers are theoretical and apply
only over very large sample sizes.

## Install

```toml
[dependencies]
blackjack-solver = "0.3"
```

Or:

```bash
cargo add blackjack-solver
```

`blackjack-evaluator` types are re-exported from `blackjack-solver`; add
the evaluator directly only if you want the primitives without the trait.

## Quick start

```rust
use blackjack_solver::{
    EvSolver, NaiveSolver, GameState, Rule, RuleBuilder,
    Surrender, SurrenderScope,
};
use blackjack_evaluator::{Card, Deck, HandState, TenRank};

// Build a custom rule (Vegas Strip S17 + Late Surrender on all up-cards)
let rule = RuleBuilder::new()
    .surrender(Surrender::Late(SurrenderScope::All))
    .build();

// 16 vs T — the classic surrender candidate
let state = GameState {
    rule,
    dealer_card: Card::V10(TenRank::T),
    player_hand: HandState::from_cards(&[Card::V10(TenRank::T), Card::V6]),
    deck: Deck::new(8),
    player_card_count: 2,
    split_count: 0,
};

let solver = NaiveSolver;
let stand = solver.ev_stand(&state).unwrap();
let hit   = solver.ev_hit(&state).unwrap();
let best  = solver.ev(&state).unwrap();  // max over stand/hit/double/split/surrender
println!("stand: {stand}, hit: {hit}, best: {best}");
```

Run the bundled example:

```bash
cargo run --example basic --release
```

For a whole-round expectation (one number per rule, integrating over all
initial deals):

```rust
use blackjack_solver::{RoundEvSolver, NaiveSolver, Rule};
use blackjack_evaluator::Deck;

let rule = Rule::single_deck_standard();
let deck = Deck::new(1);
let house_edge = NaiveSolver.round_ev(&rule, &deck).unwrap();
println!("{house_edge}");  // rational, e.g. -127/52000
```

> **Performance note**: `NaiveSolver` is rational-arithmetic correct but
> slow. An 8-deck `round_ev` takes minutes; use a custom `impl EvSolver`
> with composition-dependent caching for production. The naive impl
> exists for correctness validation and small-deck scenarios.

## Built-in rule presets

| Method | Description |
|---|---|
| `Rule::default()` / `Rule::evolution_classic()` | Evolution Classic 8-deck S17 |
| `Rule::single_deck_standard()` | Griffin 1-deck S17 reference |
| `Rule::macau_standard()` | 6-deck S17 + Double Any + DAS + Late Surrender (All) |
| `Rule::european_standard()` | 6-deck S17 NHC + Early Surrender (Ace) + DAS |
| `Rule::vegas_strip_s17()` | 6-deck S17 + DAS + Late Surrender + full peek |
| `Rule::vegas_strip_h17()` | Same as S17 but dealer hits soft 17 |
| `Rule::vegas_double_deck()` | 2-deck H17, no DAS, no surrender |
| `Rule::evolution_free_bet()` | Free double 9/10/11 + free split + push 22 |
| `Rule::evolution_power()` | 9 + 10 removed + triple/quadruple down |
| `Rule::evolution_infinite()` | + 6-card Charlie + hard-17 stand forced |
| `Rule::evolution_always6()` | Dealer always 6 + 0.61:1 win payout |
| `Rule::evolution_lightning_with_multiplier(N)` | Multipliers + Lightning Fee |
| `Rule::atlantic_city()` | 8-deck H17 + Double Any + DAS, no surrender / no RSA |

## Implementing your own solver

`NaiveSolver` is the minimum viable reference. For production-grade
performance you'll likely want your own `impl EvSolver` based on
composition-dependent EV with subset enumeration, Nairn's exact split
algorithm, or whatever approach fits your use case:

```rust
use blackjack_solver::{EvSolver, GameState, EvResult, BjcError};

struct MySolver { /* cache, etc. */ }

impl EvSolver for MySolver {
    fn ev(&self, state: &GameState) -> Result<EvResult, BjcError> {
        // ... your algorithm here ...
        # Ok(num_rational::Ratio::from_integer(0u32.into()))
    }
    // ... ev_stand, ev_hit, ev_double, ev_split, ev_surrender ...
}
```

References for implementing exact blackjack EV:

- Griffin, *The Theory of Blackjack* (1979) — single-deck reference
- Wong, *Professional Blackjack* (1994) — counting & strategy deviations
- Nairn, "Exact computation of the blackjack expectation including
  splits", *Chance* (2008) — sub-hand split tree algorithm

## License & SaaS

This project is licensed under
**[GNU AGPL-3.0-or-later](LICENSE)**.

Key implication versus MIT / Apache: if you **modify** this code and offer
it as a **network service** (SaaS, hosted API, web app), you **must** make
your modified source code available to your users. This applies even if
you never distribute binaries — running modified AGPL code as a service
triggers the source-disclosure requirement.

If you're embedding this in a private internal tool, distributing a
desktop / mobile app, or just experimenting locally — AGPL imposes
substantially the same obligations as GPL-3.0. You retain full freedom to
use, modify, and study the code.

If AGPL is incompatible with your business model, please reach out for
commercial licensing options.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Bug reports + PRs welcome.

## Citation

If you use this in academic work:

```bibtex
@software{blackjack_counting_calculator,
  author  = {kyohah},
  title   = {blackjack-counting-calculator: Exact EV computation for blackjack variants},
  url     = {https://github.com/kyohah/blackjack-counting-calculator},
  year    = {2026}
}
```

## Related

- **Web app**: [evsolver.app](https://evsolver.app)
- **Android app**: [Google Play](https://play.google.com/store/apps/details?id=com.odenllcjp.bjc)
