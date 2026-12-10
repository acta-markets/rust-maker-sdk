mod server_auth;
mod server_query;
mod server_quote;
mod server_rfq;
mod server_vault;

pub use server_auth::*;
pub use server_query::*;
pub use server_quote::*;
pub use server_rfq::*;
pub use server_vault::*;

use crate::types::unix_time::UnixMillis;
use std::time::SystemTime;

use crate::types::ids::DurationSeconds;
use crate::types::{
    AuthRequiredAction, CapError, DbFeature, QuoteLockedReason, RateLimitReason, ReferralCode,
    RfqStateError, TakerStatus, UserRole,
};
use serde::{Deserialize, Serialize};
use serde_with::serde_as;
use strum::{IntoStaticStr, VariantNames as _};
use uuid::Uuid;

use super::common::WsChannel;
use super::error_code::WsErrorCode;
use super::market::MarketInfo;

#[derive(Debug, Clone, Serialize, Deserialize, IntoStaticStr, strum::VariantNames)]
#[serde(tag = "type", content = "data")]
pub enum ServerMessage {
    Welcome(WelcomeData),
    VersionMismatch(VersionMismatchData),
    AuthRequest(AuthRequestData),
    AuthSuccess(AuthSuccessData),
    VaultAuthSuccess(VaultAuthSuccessData),
    AuthError(AuthErrorData),
    LogoutSuccess(LogoutSuccessData),
    RfqCreated(RfqCreatedMessage),
    RfqBroadcast(RfqBroadcastMessage),
    QuoteUpdate(QuoteUpdateMessage),
    RfqUpdate(RfqUpdateMessage),
    QuoteReceived(QuoteReceivedMessage),
    QuotesUpdate(QuotesUpdateMessage),
    IndicativePrices(IndicativePricesMessage),
    IndicativePricesRequest(super::client::IndicativePricesRequestMessage),
    ActiveRfqs(ActiveRfqsData),
    MakerPositions(MakerPositionsMessage),
    MyQuotes(MyQuotesMessage),
    MakerMarkets(MakerMarketsMessage),
    TokenCaps(TokenCapsData),
    MyCaps(MyCapsData),
    QuoteCheck(QuoteCheckData),
    MyTrades(MyTradesMessage),
    EarnSummary(EarnSummaryData),
    MmSummary(MmSummaryData),
    TokenMarketsInfo(TokenMarketsInfoData),
    RfqSkipped(RfqSkippedMessage),
    Subscriptions(SubscriptionsMessage),
    MyActiveRfqs(MyActiveRfqsData),
    OrderStatus(OrderStatusMessage),
    OrderUpdate(OrderUpdateMessage),
    SponsoredTxToSign(SponsoredTxToSignData),
    MarketCreated(MarketInfo),
    MarketFinalized(MarketFinalizedData),
    ChainEvent(ChainEventMessage),
    Snapshot(SnapshotMessage),
    Positions(PositionsData),
    PositionSummary(PositionSummaryData),
    Markets(MarketsData),
    MarketDescriptors(MarketDescriptorsData),
    Expiries(ExpiriesData),
    Tokens(TokensData),
    TradeExecuted(TradeExecutedMessage),
    PositionUpdated(PositionUpdatedMessage),
    MakerCapsUpdated(MakerCapsUpdatedMessage),
    StatsUpdate(StatsUpdateMessage),
    Pong(PongData),
    Reply(ReplyMessage),
    Error(ServerError),
    SubscriptionUpdated(SubscriptionUpdatedData),
    RequireInvite,
    InviteRedeemed(InviteRedeemedData),
    ReferralCodeClaimed(ReferralCodeClaimedData),
    MyReferralInfo(MyReferralInfoData),
    VaultProjectionAdvanced(VaultProjectionAdvancedData),
    VaultCatalogChanged(VaultCatalogChangedData),
    ReferenceChanged(ReferenceChangedData),
    SwapStatus(SwapStatusMessage),
    SwapSettled(SwapSettledMessage),
    /// A frame `type` this SDK version does not know.
    #[serde(skip)]
    Unknown(UnknownFrame),
}

/// A frame of a `type` added after this SDK version; `data` is its raw payload.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct UnknownFrame {
    #[serde(rename = "type")]
    pub frame_type: String,
    #[serde(default)]
    pub data: serde_json::Value,
}

/// Whether a rejected submission can have reached the keeper pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Delivery {
    /// The failed request does not hand a transaction off.
    NotApplicable,
    NotForwarded,
    /// The signed transaction may be in flight.
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InviteRedeemedData {
    pub request_id: Uuid,
    pub referral_code: ReferralCode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReferralCodeClaimedData {
    pub request_id: Uuid,
    pub referral_code: ReferralCode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MyReferralInfoData {
    pub request_id: Uuid,
    pub referral_code: ReferralCode,
    pub status: TakerStatus,
    pub total_invited: u64,
    pub invited_this_period: u64,
    pub max_invites_per_period: u32,
    pub next_slot: InviteSlot,
}

/// Whether the period has an invite left, when its oldest invite frees one, or that a zero
/// limit allows none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum InviteSlot {
    Available {},
    FreesIn { seconds: u64 },
    None {},
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InviteErrorReason {
    InvalidCode,
    CodeExhausted,
    CodeExpired,
    CodeDisabled,
    CodeOwnerInactive,
    CodeOwnerBlacklisted,
    AlreadyRegistered,
    InternalError,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClaimErrorReason {
    NotRegistered,
    InvalidFormat,
    CodeTaken,
    Reserved,
    InternalError,
}

#[derive(
    Debug, Clone, Serialize, Deserialize, IntoStaticStr, strum::VariantNames, thiserror::Error,
)]
#[serde(tag = "type", content = "data")]
pub enum ServerError {
    #[error("Must be authenticated to {action}")]
    Unauthenticated { action: AuthRequiredAction },

    #[error("Only {role} can {action}")]
    Unauthorized {
        role: UserRole,
        action: AuthRequiredAction,
    },

    #[error("RFQ not found")]
    RfqNotFound,

    #[error("RFQ is not accepting quotes")]
    RfqNotActive,

    #[error("RFQ is already locked by another order")]
    RfqAlreadyLocked,

    #[error("{state}")]
    InvalidState { state: RfqStateError },

    /// Your own quote is the one the RFQ is locked on and may still fill; your other quotes on
    /// the RFQ were cancelled, each with its own `cancelled` update.
    #[error("Cannot cancel quote: {reason}")]
    QuoteLocked { reason: QuoteLockedReason },

    #[error("Quote not found")]
    QuoteNotFound,

    #[error("Quote has expired")]
    QuoteExpired,

    #[error("Quote valid_until too short; must be at least {min_seconds}s from now")]
    QuoteExpiryTooShort { min_seconds: u32 },

    #[error("Strike is not an allowed option for this RFQ")]
    InvalidStrike,

    #[error("Quote valid_until is invalid")]
    InvalidValidUntil,

    #[error("Order ID does not match")]
    OrderIdMismatch,

    #[error("Unknown order ID")]
    UnknownOrder,

    #[error("Signature timeout; please select another quote")]
    SignatureTimeout,

    #[error("Market underlying oracle not available yet (listener sync; retry)")]
    OracleNotReady,

    #[error("Oracle price stale for underlying oracle (age={age_seconds}s)")]
    OraclePriceStale { age_seconds: DurationSeconds },

    #[error("Oracle price not ready for underlying oracle")]
    OraclePriceNotReady,

    #[error("The market does not open this position type")]
    InvalidPositionType,

    #[error("Invalid market pubkey: {pubkey}")]
    InvalidMarket { pubkey: String },

    #[error(
        "MarketDescriptors requires underlying/quote oracle PDAs + decimals for all active markets; missing: {details}"
    )]
    MarketMetadataIncomplete { details: String },

    #[error("Tokens requires decimals for all active markets; missing: {details}")]
    TokenMetadataIncomplete { details: String },

    #[error("{0}")]
    RateLimit(RateLimitReason),

    #[error("rate limit exceeded; retry after {retry_after_ms} ms")]
    RateLimited { retry_after_ms: u64 },

    #[error("{0}")]
    Cap(CapError),

    #[error("Unexpected kernel response")]
    InternalError,

    #[error("Kernel not available")]
    KernelNotAvailable,

    #[error("{feature} requires DB")]
    DbDisabled { feature: DbFeature },

    #[error("Server is shutting down")]
    ServerShuttingDown,

    #[error("Invite required to trade")]
    InviteRequired,

    #[error("Invite error: {0:?}")]
    Invite(InviteErrorReason),

    #[error("Claim error: {0:?}")]
    Claim(ClaimErrorReason),

    #[error("Message is not allowed on {endpoint:?}; allowed endpoints: {allowed_endpoints:?}")]
    WrongEndpoint {
        endpoint: super::common::WsEndpointKind,
        allowed_endpoints: Vec<super::common::WsEndpointKind>,
    },

    #[error("{message}")]
    Generic { code: WsErrorCode, message: String },
}

impl ServerError {
    /// The RFQ or quote moved on before the request arrived (locked, closed, expired, gone).
    /// Normal quoting races, not faults.
    pub const fn is_quote_race(&self) -> bool {
        matches!(
            self,
            Self::RfqNotFound
                | Self::RfqNotActive
                | Self::RfqAlreadyLocked
                | Self::QuoteLocked { .. }
                | Self::QuoteNotFound
                | Self::QuoteExpired
        )
    }
}

#[serde_as]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WelcomeData {
    pub protocol_version: String,
    pub server_version: String,
    pub min_supported_version: String,
    #[serde_as(as = "UnixMillis")]
    pub server_now_at_ms: SystemTime,
    /// Earliest accepted quote `valid_until` is now plus this.
    pub min_quote_validity_seconds: u32,
    /// A quote stays executable only while `valid_until - settlement_buffer_seconds > now`.
    pub settlement_buffer_seconds: u32,
    pub rate_limits: WsRateLimits,
}

/// Message budgets of this connection. A message costs 1, `SwapQuote` 5 and
/// `BatchQuotes` one per quote.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WsRateLimits {
    /// Every message except quotes; exceeding it closes the connection with `4003`.
    pub connection: RateLimit,
    /// All connections of the authenticated wallet together; exceeding it closes with `4003`.
    pub wallet: RateLimit,
    /// The per-category limits below reject only the message, with `rate_limited`.
    pub rfqs: RateLimit,
    pub queries: RateLimit,
    /// Once a maker or Vault operator authenticates, this one bucket replaces all limits above;
    /// `null` where the endpoint has no liquidity-provider sessions.
    #[serde(deserialize_with = "crate::ws::types::common::deserialize_required_nullable")]
    pub liquidity_provider: Option<RateLimit>,
}

/// A token bucket: `burst` messages at once, refilled at `per_second`; `0` = unlimited.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RateLimit {
    pub per_second: u32,
    pub burst: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionMismatchData {
    pub requested_version: String,
    pub server_version: String,
    pub min_supported_version: String,
    pub message: String,
}

#[serde_as]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PongData {
    #[serde_as(as = "UnixMillis")]
    pub server_now_at_ms: SystemTime,
}

impl ServerMessage {
    #[must_use]
    pub const fn request_id(&self) -> Option<Uuid> {
        match self {
            Self::SubscriptionUpdated(m) => Some(m.request_id),
            Self::Subscriptions(m) => Some(m.request_id),
            Self::Positions(m) => Some(m.request_id),
            Self::PositionSummary(m) => Some(m.request_id),
            Self::Markets(m) => Some(m.request_id),
            Self::MarketDescriptors(m) => Some(m.request_id),
            Self::Expiries(m) => Some(m.request_id),
            Self::Tokens(m) => Some(m.request_id),
            Self::ActiveRfqs(m) => Some(m.request_id),
            Self::MyActiveRfqs(m) => Some(m.request_id),
            Self::MakerPositions(m) => Some(m.request_id),
            Self::MyQuotes(m) => Some(m.request_id),
            Self::MyTrades(m) => Some(m.request_id),
            Self::MakerMarkets(m) => Some(m.request_id),
            Self::OrderStatus(m) => Some(m.request_id),
            Self::IndicativePrices(m) => Some(m.request_id),
            Self::TokenCaps(m) => Some(m.request_id),
            Self::MyCaps(m) => Some(m.request_id),
            Self::QuoteCheck(m) => Some(m.request_id),
            Self::EarnSummary(m) => Some(m.request_id),
            Self::MmSummary(m) => Some(m.request_id),
            Self::TokenMarketsInfo(m) => Some(m.request_id),
            Self::Reply(m) => Some(m.request_id),
            Self::InviteRedeemed(m) => Some(m.request_id),
            Self::ReferralCodeClaimed(m) => Some(m.request_id),
            Self::MyReferralInfo(m) => Some(m.request_id),
            Self::SwapStatus(m) => Some(m.request_id),

            Self::Welcome(_)
            | Self::VersionMismatch(_)
            | Self::AuthRequest(_)
            | Self::AuthSuccess(_)
            | Self::VaultAuthSuccess(_)
            | Self::VaultProjectionAdvanced(_)
            | Self::VaultCatalogChanged(_)
            | Self::ReferenceChanged(_)
            | Self::SwapSettled(_)
            | Self::AuthError(_)
            | Self::LogoutSuccess(_)
            | Self::RfqCreated(_)
            | Self::RfqBroadcast(_)
            | Self::QuoteUpdate(_)
            | Self::RfqUpdate(_)
            | Self::QuoteReceived(_)
            | Self::QuotesUpdate(_)
            | Self::IndicativePricesRequest(_)
            | Self::RfqSkipped(_)
            | Self::OrderUpdate(_)
            | Self::SponsoredTxToSign(_)
            | Self::MarketCreated(_)
            | Self::MarketFinalized(_)
            | Self::ChainEvent(_)
            | Self::Snapshot(_)
            | Self::TradeExecuted(_)
            | Self::PositionUpdated(_)
            | Self::MakerCapsUpdated(_)
            | Self::StatsUpdate(_)
            | Self::Pong(_)
            | Self::Error(_)
            | Self::RequireInvite
            | Self::Unknown(_) => None,
        }
    }
}

/// Parse a server frame. Unknown fields are ignored and an unknown `type` is
/// [`ServerMessage::Unknown`]; an unknown variant or code inside a known frame is an error.
pub fn parse_server_message(text: &str) -> Result<ServerMessage, serde_json::Error> {
    serde_json::from_str(text).or_else(|error| match serde_json::from_str::<UnknownFrame>(text) {
        Ok(frame) if !ServerMessage::VARIANTS.contains(&frame.frame_type.as_str()) => {
            Ok(ServerMessage::Unknown(frame))
        }
        _ => Err(error),
    })
}

/// The one answer to a command that carried a `request_id`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplyMessage {
    pub request_id: Uuid,
    pub result: ReplyResult,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ReplyResult {
    Accepted,
    /// Channels this request added; ones already subscribed are left out.
    Subscribed {
        channels: Vec<WsChannel>,
    },
    Unsubscribed {
        channels: Vec<WsChannel>,
    },
    SwapQuote(SwapQuote),
    /// Durable enqueue acknowledgement, not chain confirmation.
    SwapSubmitted {
        execution_id: crate::types::ids::OrderId,
    },
    Error {
        error: ServerError,
        delivery: Delivery,
    },
}

impl ReplyMessage {
    #[must_use]
    pub const fn error(&self) -> Option<&ServerError> {
        match &self.result {
            ReplyResult::Error { error, .. } => Some(error),
            _ => None,
        }
    }

    #[must_use]
    pub const fn delivery(&self) -> Option<Delivery> {
        match &self.result {
            ReplyResult::Error { delivery, .. } => Some(*delivery),
            _ => None,
        }
    }
}

impl ReplyMessage {
    /// Rejected before any transaction handoff could happen.
    #[must_use]
    pub const fn rejected(request_id: Uuid, error: ServerError) -> Self {
        Self::failed(request_id, error, Delivery::NotApplicable)
    }

    #[must_use]
    pub const fn failed(request_id: Uuid, error: ServerError, delivery: Delivery) -> Self {
        Self {
            request_id,
            result: ReplyResult::Error { error, delivery },
        }
    }

    #[must_use]
    pub const fn accepted(request_id: Uuid) -> Self {
        Self {
            request_id,
            result: ReplyResult::Accepted,
        }
    }
}
