# NOVA DeFi Credit Intelligence Runtime

## Mission

Build a multi-chain, evidence-backed credit and lending intelligence runtime that can reconstruct protocol state, calculate credit/risk, detect opportunities, authorize bounded actions, reconcile settlement, and replay every material decision.

This subsystem is implemented inside the existing NOVA Cargo workspace. It is not a separate repository and must reuse NOVA primitives for evidence, provenance, authority, permits, state, and replay.

## Non-goals for the first milestone

- No mainnet transaction execution.
- No custody of user funds.
- No autonomous capital allocation.
- No assumption that protocol accounting semantics are interchangeable.
- No use of floating-point arithmetic for money, rates, prices, or collateral valuation.

## Runtime boundaries

1. Protocol Reality: chain-specific block, account, event, and protocol state reconstruction.
2. Canonical Market Model: normalized cross-protocol representation without erasing protocol-specific semantics.
3. Credit & Risk: collateral, debt, LTV, health factor, oracle integrity, liquidity, and bad-debt analysis.
4. Opportunity Intelligence: rate spread, carry, liquidation, and cross-market opportunities.
5. Authority & Execution: capability, policy, permit, bounded transaction construction, simulation, and submission.
6. Evidence & Adjudication: provenance, temporal availability, state roots, settlement reconciliation, attribution, and replay.

## Protocol adapter contract

Every adapter must expose:
- immutable protocol identity and adapter version;
- chain identity and canonical block reference;
- protocol-specific raw state or event evidence;
- normalized market and position snapshots;
- explicit unsupported-field markers;
- source timestamp, observation time, and availability time;
- deterministic decoding from the same raw input.

Normalization must never silently invent missing fields or map different protocol semantics to the same meaning.

## Protocol semantics

- Aave: reserve/pool accounting, aToken/debt-token indexes, reserve configuration, eMode and liquidation rules.
- Morpho: isolated market parameters, market state, shares/assets conversion, oracle and IRM per market; vault allocation is a separate layer.
- Compound III: base-asset borrowing model, collateral asset configuration, utilization and account liquidity.
- Euler: vault/market-specific accounting and module configuration; version-specific adapters required.
- Kamino: Solana account model, market/config accounts, obligation state, oracle and liquidation semantics.
- Hyperliquid: treat native margin/borrow semantics separately from HyperEVM contracts; do not infer lending-market compatibility from shared branding.

## Economic correctness

Forecast, commitment, execution, and settlement are separate records. Only reconciled settlement entries can contribute to realized profit. Every monetary value is an integer amount with an explicit asset and decimal scale. Rates and ratios use fixed-point or rational representations.

## Safety and authority

Market, oracle, risk, and opportunity agents are read/analysis-only. They cannot grant themselves authority, change risk parameters, allocate capital, or submit transactions. Execution requires an externally issued permit bound to actor, action digest, chain, market, state root, limits, nonce, and expiry.

## Verification gates

- deterministic decoding and normalization;
- arithmetic overflow and rounding tests;
- stale/future oracle rejection;
- chain and asset-unit mismatch rejection;
- credit and liquidation boundary tests;
- historical replay at a pinned block hash;
- fork simulation before any transaction execution;
- settlement reconciliation and duplicate prevention;
- adversarial tests for stale state, reorgs, oracle divergence, and partial failures.

## Implementation order

M0: canonical DeFi primitives and validation.
M1: pinned-block read-only EVM adapter and market snapshots.
M2: credit and risk calculations.
M3: liquidation and opportunity simulation.
M4: evidence-backed event ingestion and replay.
M5: policy/permit-bound execution in fork and test environments.
M6: additional protocol and chain adapters.
M7: independent lending market design, audits, and deployment gates.
