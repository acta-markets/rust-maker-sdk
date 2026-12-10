use super::ChainError;
use crate::terms::{PositionType, Scale, quote_atoms};
use crate::types::ids::{Decimals, Quantity};

pub(super) fn required_settlement(
    position_type: PositionType,
    strike: u64,
    quantity: u64,
    quote_decimals: u8,
    underlying_decimals: u8,
) -> Result<u64, ChainError> {
    match position_type {
        PositionType::CoveredCall => {
            let scale = Scale {
                quantity: Quantity::new(quantity),
                quote_decimals: Decimals::new(quote_decimals),
                underlying_decimals: Decimals::new(underlying_decimals),
            };
            quote_atoms(u128::from(strike), scale, false)
                .map_err(|_| ChainError::SettlementAmountOverflow)
        }
        PositionType::CashSecuredPut => Ok(quantity),
        other => Err(ChainError::InvalidPositionType(other as u8)),
    }
}

#[cfg(test)]
#[path = "settlement_tests.rs"]
mod tests;
