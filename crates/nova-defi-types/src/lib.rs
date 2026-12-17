//! Canonical, chain-aware DeFi domain primitives.
//!
//! This crate intentionally contains no RPC, protocol, pricing, or execution code.
//! It defines validated representations shared by protocol-specific adapters.

use nova_types::{Digest, LogicalTime};
use std::fmt;

pub const RATE_SCALE: u128 = 1_000_000_000_000_000_000;
pub const BPS_DENOMINATOR: u32 = 10_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct ChainId(pub u64);

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct BlockNumber(pub u64);

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct BlockHash(pub [u8; 32]);

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct ProtocolId(pub Digest);

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct MarketId(pub Digest);

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct PositionId(pub Digest);

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct AssetId {
    pub chain: ChainId,
    /// Canonical 32-byte address representation. EVM addresses are left-padded.
    pub address: [u8; 32],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Amount {
    pub asset: AssetId,
    pub raw: u128,
    pub decimals: u8,
}

impl Amount {
    pub fn checked_add(self, rhs: Self) -> Result<Self, DefiTypeError> {
        self.ensure_same_unit(rhs)?;
        Ok(Self {
            asset: self.asset,
            raw: self.raw.checked_add(rhs.raw).ok_or(DefiTypeError::ArithmeticOverflow)?,
            decimals: self.decimals,
        })
    }

    pub fn checked_sub(self, rhs: Self) -> Result<Self, DefiTypeError> {
        self.ensure_same_unit(rhs)?;
        Ok(Self {
            asset: self.asset,
            raw: self.raw.checked_sub(rhs.raw).ok_or(DefiTypeError::InsufficientAmount)?,
            decimals: self.decimals,
        })
    }

    fn ensure_same_unit(self, rhs: Self) -> Result<(), DefiTypeError> {
        if self.asset != rhs.asset || self.decimals != rhs.decimals {
            return Err(DefiTypeError::UnitMismatch);
        }
        Ok(())
    }
}

/// A non-negative fixed-point rate scaled by 10^18. Never use f64 for rates.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct Rate(pub u128);

impl Rate {
    pub fn from_ratio(numerator: u128, denominator: u128) -> Result<Self, DefiTypeError> {
        if denominator == 0 {
            return Err(DefiTypeError::DivisionByZero);
        }
        let scaled = numerator
            .checked_mul(RATE_SCALE)
            .ok_or(DefiTypeError::ArithmeticOverflow)?
            / denominator;
        Ok(Self(scaled))
    }
}

/// Basis points, constrained to [0, 10_000].
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct Bps(pub u32);

impl Bps {
    pub fn new(value: u32) -> Result<Self, DefiTypeError> {
        if value > BPS_DENOMINATOR {
            return Err(DefiTypeError::InvalidBasisPoints);
        }
        Ok(Self(value))
    }
}

/// Rational price: quote raw units per base raw unit, represented without floats.
/// Decimal normalization is performed by the consuming valuation engine.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RationalPrice {
    pub numerator: u128,
    pub denominator: u128,
}

impl RationalPrice {
    pub fn new(numerator: u128, denominator: u128) -> Result<Self, DefiTypeError> {
        if numerator == 0 {
            return Err(DefiTypeError::InvalidPrice);
        }
        if denominator == 0 {
            return Err(DefiTypeError::DivisionByZero);
        }
        Ok(Self { numerator, denominator })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OracleObservation {
    pub base: AssetId,
    pub quote: AssetId,
    pub price: RationalPrice,
    pub observed_at: LogicalTime,
    pub available_at: LogicalTime,
    pub block_number: BlockNumber,
    pub block_hash: BlockHash,
    pub source: Digest,
    pub confidence: Bps,
}

impl OracleObservation {
    pub fn validate(&self, now: LogicalTime, max_age: u64) -> Result<(), DefiTypeError> {
        if self.base.chain != self.quote.chain {
            return Err(DefiTypeError::CrossChainPriceRequiresBridgeProof);
        }
        if self.available_at < self.observed_at || self.observed_at > now {
            return Err(DefiTypeError::InvalidTemporalOrder);
        }
        if now.0.saturating_sub(self.observed_at.0) > max_age {
            return Err(DefiTypeError::StaleOracle);
        }
        if self.price.numerator == 0 || self.price.denominator == 0 {
            return Err(DefiTypeError::InvalidPrice);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MarketSnapshot {
    pub chain: ChainId,
    pub protocol: ProtocolId,
    pub market: MarketId,
    pub supply_asset: AssetId,
    pub debt_asset: AssetId,
    /// Total supplied claims, in supply_asset raw units.
    pub total_supply: Amount,
    /// Total outstanding debt, in debt_asset raw units.
    pub total_borrow: Amount,
    pub supply_rate: Rate,
    pub borrow_rate: Rate,
    pub observed_at: LogicalTime,
    pub block_number: BlockNumber,
    pub block_hash: BlockHash,
}

impl MarketSnapshot {
    pub fn validate(&self) -> Result<(), DefiTypeError> {
        if self.supply_asset.chain != self.chain || self.debt_asset.chain != self.chain {
            return Err(DefiTypeError::ChainMismatch);
        }
        if self.supply_asset != self.debt_asset
            || self.total_supply.asset != self.supply_asset
            || self.total_borrow.asset != self.debt_asset
        {
            return Err(DefiTypeError::UnitMismatch);
        }
        if self.total_supply.raw == 0 {
            return Err(DefiTypeError::EmptyMarket);
        }
        if self.total_supply.decimals != self.total_borrow.decimals {
            return Err(DefiTypeError::UnitMismatch);
        }
        if self.total_borrow.raw > self.total_supply.raw {
            return Err(DefiTypeError::InvalidUtilization);
        }
        Ok(())
    }

    pub fn utilization(&self) -> Result<Rate, DefiTypeError> {
        if self.total_supply.raw == 0 {
            return Err(DefiTypeError::EmptyMarket);
        }
        Rate::from_ratio(self.total_borrow.raw, self.total_supply.raw)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CollateralConfig {
    pub asset: AssetId,
    pub ltv: Bps,
    pub liquidation_threshold: Bps,
    pub liquidation_bonus: Bps,
}

impl CollateralConfig {
    pub fn validate(&self) -> Result<(), DefiTypeError> {
        if self.ltv.0 > self.liquidation_threshold.0 {
            return Err(DefiTypeError::InvalidRiskParameters);
        }
        if self.liquidation_threshold.0 == 0 {
            return Err(DefiTypeError::InvalidRiskParameters);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DefiTypeError {
    ArithmeticOverflow,
    InsufficientAmount,
    UnitMismatch,
    DivisionByZero,
    InvalidBasisPoints,
    InvalidPrice,
    InvalidTemporalOrder,
    StaleOracle,
    CrossChainPriceRequiresBridgeProof,
    ChainMismatch,
    EmptyMarket,
    InvalidUtilization,
    InvalidRiskParameters,
}

impl fmt::Display for DefiTypeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for DefiTypeError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset(chain: u64, byte: u8) -> AssetId {
        let mut address = [0; 32];
        address[31] = byte;
        AssetId { chain: ChainId(chain), address }
    }

    #[test]
    fn amount_addition_rejects_unit_mismatch() {
        let a = Amount { asset: asset(1, 1), raw: 10, decimals: 6 };
        let b = Amount { asset: asset(1, 1), raw: 10, decimals: 18 };
        assert_eq!(a.checked_add(b), Err(DefiTypeError::UnitMismatch));
    }

    #[test]
    fn amount_arithmetic_is_checked() {
        let a = Amount { asset: asset(1, 1), raw: u128::MAX, decimals: 6 };
        let b = Amount { asset: asset(1, 1), raw: 1, decimals: 6 };
        assert_eq!(a.checked_add(b), Err(DefiTypeError::ArithmeticOverflow));
    }

    #[test]
    fn rate_uses_integer_fixed_point() {
        assert_eq!(Rate::from_ratio(1, 4).unwrap(), Rate(RATE_SCALE / 4));
    }

    #[test]
    fn basis_points_are_bounded() {
        assert_eq!(Bps::new(10_001), Err(DefiTypeError::InvalidBasisPoints));
        assert_eq!(Bps::new(10_000).unwrap(), Bps(10_000));
    }

    #[test]
    fn oracle_rejects_stale_observation() {
        let observation = OracleObservation {
            base: asset(1, 1),
            quote: asset(1, 2),
            price: RationalPrice::new(2, 1).unwrap(),
            observed_at: LogicalTime(10),
            available_at: LogicalTime(10),
            block_number: BlockNumber(100),
            block_hash: BlockHash([1; 32]),
            source: Digest([2; 32]),
            confidence: Bps(9_900),
        };
        assert_eq!(observation.validate(LogicalTime(20), 5), Err(DefiTypeError::StaleOracle));
    }

    #[test]
    fn oracle_rejects_implicit_cross_chain_price() {
        let observation = OracleObservation {
            base: asset(1, 1),
            quote: asset(2, 2),
            price: RationalPrice::new(2, 1).unwrap(),
            observed_at: LogicalTime(10),
            available_at: LogicalTime(10),
            block_number: BlockNumber(100),
            block_hash: BlockHash([1; 32]),
            source: Digest([2; 32]),
            confidence: Bps(9_900),
        };
        assert_eq!(
            observation.validate(LogicalTime(10), 5),
            Err(DefiTypeError::CrossChainPriceRequiresBridgeProof)
        );
    }

    #[test]
    fn collateral_ltv_cannot_exceed_liquidation_threshold() {
        let config = CollateralConfig {
            asset: asset(1, 1),
            ltv: Bps(8_000),
            liquidation_threshold: Bps(7_500),
            liquidation_bonus: Bps(500),
        };
        assert_eq!(config.validate(), Err(DefiTypeError::InvalidRiskParameters));
    }
}
