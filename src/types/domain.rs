use serde::{Deserialize, Serialize};
use strum::IntoStaticStr;

use super::ids::{Balance, MarketId, Quantity};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, IntoStaticStr)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum RfqCloseReason {
    Expired,
    TakerCancelled,
    Filled,
    MarketExpired,
    /// No maker could receive the RFQ, so it closed at once instead of at its TTL.
    NoEligibleMakers,
    /// The server stopped before the order reached the keeper; quotes are cancelled.
    ServerShutdown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, IntoStaticStr)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum QuoteFinalStatus {
    Expired,
    Outbid,
    Cancelled,
    Filled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, IntoStaticStr)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum QuoteCancelReason {
    Requested,
    RiskCheck,
    /// The session sent `on_disconnect: cancel_quotes` and disconnected.
    MakerDisconnected,
    /// A newer quote from the same maker took this order's place.
    Replaced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, IntoStaticStr)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum QuoteExpiryReason {
    Expired,
    ExpiringSoon,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, IntoStaticStr)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum RfqAvailableAgainReason {
    SignatureTimeout,
    TxFailed,
    TxBuildFailed,
}

impl std::fmt::Display for RfqAvailableAgainReason {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.into())
    }
}

// Cap rows: `max` is the limit, `0` = unlimited; `utilization` is `used / max`, `0.0` when unlimited.

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenCapInfo {
    pub underlying_mint: crate::Address32,
    pub symbol: String,
    pub used: Quantity,
    pub max: Quantity,
    pub utilization: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketCapInfo {
    pub market_pda: MarketId,
    pub used: Quantity,
    pub max: Quantity,
    pub utilization: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MakerPositionCapInfo {
    pub used: u32,
    pub max: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MakerNotionalCapInfo {
    pub underlying_mint: crate::Address32,
    pub symbol: String,
    pub used: Quantity,
    pub max: Quantity,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MakerBalanceCapInfo {
    pub mint: crate::Address32,
    pub symbol: String,
    pub decimals: u8,
    pub deposited: Balance,
    pub committed: Balance,
    pub available: Balance,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuoteCapInfo {
    pub quote_mint: crate::Address32,
    pub symbol: String,
    pub used: Balance,
    pub max: Balance,
    pub utilization: f64,
}

/// Platform-wide cash-settled spread liability for one quote mint.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuoteLiabilityCapInfo {
    pub quote_mint: crate::Address32,
    pub symbol: String,
    pub used: Balance,
    pub max: Balance,
}

/// Why an order can no longer land: a kind to act on and the diagnostic text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrderFailure {
    #[serde(rename = "type")]
    pub kind: OrderFailureKind,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, IntoStaticStr)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum OrderFailureKind {
    /// The RFQ closed while the order waited for its signature; `message` names the reason.
    RfqClosed,
    UnknownOrder,
    OrderIdMismatch,
    SignatureTimeout,
    SponsoredTxNotReady,
    TxBuildFailed,
    OrderAlreadySubmitted,
    /// The server could not hand the transaction to its keeper.
    NotSubmitted,
    /// The quote's `valid_until` passed before the transaction landed.
    Expired,
    /// The finalized chain rejected the transaction.
    RejectedOnChain,
    /// The keeper gave up on the transaction.
    SettlementFailed,
}

impl std::fmt::Display for OrderFailure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", <&str>::from(self.kind), self.message)
    }
}

/// Why a vault swap failed: a kind to act on and the keeper's last error.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SwapFailure {
    #[serde(rename = "type")]
    pub kind: SwapFailureKind,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, IntoStaticStr)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum SwapFailureKind {
    /// The keeper could not read the handoff.
    InvalidHandoff,
    /// The keeper could not load the market or vault the swap needs.
    MarketUnavailable,
    /// The transaction was not landed.
    SubmissionFailed,
    /// The finalized chain rejected the transaction.
    RejectedOnChain,
}

impl std::fmt::Display for SwapFailure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", <&str>::from(self.kind), self.message)
    }
}
