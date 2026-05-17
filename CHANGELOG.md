# Changelog

All notable changes to this project will be documented in this file.
Format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/);
versioning is [SemVer](https://semver.org/).

## [Unreleased]

## [0.3.0] — 2026-05-18

Initial public release.

### blackjack-solver 0.3.0

- `EvSolver` + `PreRoundEvSolver` traits — pluggable EV computation
- `GameState` owned-data input type
- `EvResult = Ratio<BigInt>` exact rational arithmetic
- `NaiveSolver` reference impl (surrender + Option availability)
- Full `Rule` builder with 13+ variant presets (Free Bet, Lightning,
  Power, Always 6, Macau, Vegas Strip S17/H17, Vegas Double Deck,
  European, Single Deck, Pragmatic Play, Atlantic City, …)

### blackjack-evaluator 0.1.0

- `Card`, `Deck`, `HandState`, `HandScore`, `TenRank` primitive types
- Strict / fine-grained ten-rank tracking
- SIMD per-rank deck arithmetic (safe portable)

[Unreleased]: https://github.com/kyohah/blackjack-counting-calculator/compare/v0.3.0...HEAD
[0.3.0]: https://github.com/kyohah/blackjack-counting-calculator/releases/tag/v0.3.0
