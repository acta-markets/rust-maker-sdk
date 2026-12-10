use super::common::{Cursor, MintScope, PositionStatus, QueryFilter};
use crate::Address32;
use crate::types::unix_time::UnixSeconds;
use std::time::SystemTime;

use serde::{Deserialize, Serialize};
use serde_with::serde_as;
use uuid::Uuid;

use crate::terms::{LegKind, SignedPrice, Terms};
use crate::types::{MarketId, OrderId, Quantity, TakerSide};

#[serde_as]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetPositionsMessage {
    pub request_id: Uuid,
    pub market_pda: QueryFilter<Address32>,
    pub underlying_mint: QueryFilter<Address32>,
    pub status: QueryFilter<Vec<PositionStatus>>,
    #[serde_as(as = "Option<UnixSeconds>", no_default)]
    pub min_expiry_ts: Option<SystemTime>,
    pub limit: u32,
    pub cursor: Cursor,
}

impl Default for GetPositionsMessage {
    fn default() -> Self {
        Self {
            request_id: Uuid::new_v4(),
            market_pda: QueryFilter::All {},
            underlying_mint: QueryFilter::All {},
            status: QueryFilter::All {},
            limit: 50,
            cursor: Cursor::Start {},
            min_expiry_ts: None,
        }
    }
}

macro_rules! default_request {
    ($type:ty) => {
        impl Default for $type {
            fn default() -> Self {
                Self {
                    request_id: Uuid::new_v4(),
                    limit: crate::paging::MAX_PAGE_SIZE,
                    cursor: Cursor::Start {},
                }
            }
        }
    };
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetMarketsMessage {
    pub limit: u32,
    pub cursor: Cursor,
    pub request_id: Uuid,
}
default_request!(GetMarketsMessage);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetActiveRfqsMessage {
    pub request_id: Uuid,
    pub limit: u32,
    pub cursor: Cursor,
}
impl Default for GetActiveRfqsMessage {
    fn default() -> Self {
        Self {
            request_id: Uuid::new_v4(),
            limit: crate::paging::MAX_PAGE_SIZE,
            cursor: Cursor::Start {},
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetTokenCapsMessage {
    pub limit: u32,
    pub cursor: Cursor,
    pub request_id: Uuid,
    pub include_markets: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetMyCapsMessage {
    pub limit: u32,
    pub cursor: Cursor,
    pub request_id: Uuid,
}

/// Maker-only dry run of cap admission for a would-be quote: the same checks
/// `Quote` runs, reserving nothing. A passing check is advice, not a hold.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckQuoteMessage {
    pub request_id: Uuid,
    pub market_pda: MarketId,
    pub quantity: Quantity,
    /// The signed price per package unit, as on `Quote`.
    pub price: SignedPrice,
    pub terms: Terms,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetSubscriptionsMessage {
    pub limit: u32,
    pub cursor: Cursor,
    pub request_id: Uuid,
}
default_request!(GetSubscriptionsMessage);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetMarketDescriptorsMessage {
    pub limit: u32,
    pub cursor: Cursor,
    pub request_id: Uuid,
    /// One market's descriptor, or every active market's.
    pub market_pda: QueryFilter<Address32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetTokensMessage {
    pub limit: u32,
    pub cursor: Cursor,
    pub request_id: Uuid,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetExpiriesMessage {
    pub limit: u32,
    pub cursor: Cursor,
    pub request_id: Uuid,
    pub underlying_mint: QueryFilter<Address32>,
    pub quote_mint: QueryFilter<Address32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetOrderStatusMessage {
    pub request_id: Uuid,
    pub order_id: OrderId,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetMyActiveRfqsMessage {
    pub request_id: Uuid,
    pub limit: u32,
    pub cursor: Cursor,
}
impl Default for GetMyActiveRfqsMessage {
    fn default() -> Self {
        Self {
            request_id: Uuid::new_v4(),
            limit: crate::paging::MAX_PAGE_SIZE,
            cursor: Cursor::Start {},
        }
    }
}

#[serde_as]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetMakerPositionsMessage {
    pub request_id: Uuid,
    pub market_pda: QueryFilter<Address32>,
    pub underlying_mint: QueryFilter<Address32>,
    pub status: QueryFilter<Vec<PositionStatus>>,
    #[serde_as(as = "Option<UnixSeconds>", no_default)]
    pub min_expiry_ts: Option<SystemTime>,
    /// Page size in `1..=200`; anything else is rejected with `invalid_limit`.
    pub limit: u32,
    pub cursor: Cursor,
}

#[serde_as]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetMyQuotesMessage {
    pub limit: u32,
    pub cursor: Cursor,
    pub request_id: Uuid,
    pub scope: MakerQuoteScope,
}

impl Default for GetMyQuotesMessage {
    fn default() -> Self {
        Self {
            request_id: Uuid::new_v4(),
            scope: MakerQuoteScope::Live {},
            limit: crate::paging::MAX_PAGE_SIZE,
            cursor: Cursor::Start {},
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum MakerQuoteScope {
    Live {},
    History {},
}

#[serde_as]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetMarketsForMakerMessage {
    pub limit: u32,
    pub cursor: Cursor,
    pub request_id: Uuid,
    pub underlying_mints: MintScope,
    pub quote_mints: MintScope,
    #[serde_as(as = "Option<UnixSeconds>", no_default)]
    pub min_expiry_ts: Option<SystemTime>,
    #[serde_as(as = "Option<UnixSeconds>", no_default)]
    pub max_expiry_ts: Option<SystemTime>,
}

impl Default for GetMarketsForMakerMessage {
    fn default() -> Self {
        Self {
            request_id: Uuid::new_v4(),
            limit: crate::paging::MAX_PAGE_SIZE,
            cursor: Cursor::Start {},
            underlying_mints: MintScope::All {},
            quote_mints: MintScope::All {},
            min_expiry_ts: None,
            max_expiry_ts: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CancelAllQuotesMessage {
    pub request_id: Uuid,
    pub market_pda: QueryFilter<Address32>,
}

impl Default for CancelAllQuotesMessage {
    fn default() -> Self {
        Self {
            request_id: Uuid::new_v4(),
            market_pda: QueryFilter::All {},
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetIndicativePricesMessage {
    pub limit: u32,
    pub cursor: Cursor,
    pub request_id: Uuid,
    pub market_pda: MarketId,
    pub kind: LegKind,
    pub side: TakerSide,
}

#[serde_as]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetMyTradesMessage {
    pub request_id: Uuid,
    pub limit: u32,
    pub cursor: Cursor,
    pub market_pda: QueryFilter<Address32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetEarnSummaryMessage {
    pub limit: u32,
    pub cursor: Cursor,
    pub request_id: Uuid,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetMmSummaryMessage {
    pub request_id: Uuid,
    pub limit: u32,
    pub cursor: Cursor,
}
impl Default for GetMmSummaryMessage {
    fn default() -> Self {
        Self {
            request_id: Uuid::new_v4(),
            limit: crate::paging::MAX_PAGE_SIZE,
            cursor: Cursor::Start {},
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetPositionSummaryMessage {
    pub limit: u32,
    pub cursor: Cursor,
    pub request_id: Uuid,
}
default_request!(GetPositionSummaryMessage);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetTokenMarketsInfoMessage {
    pub limit: u32,
    pub cursor: Cursor,
    pub request_id: Uuid,
    pub underlying_mint: Address32,
}
