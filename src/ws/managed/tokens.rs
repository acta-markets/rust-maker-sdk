//! Mint decimals from the venue token list, fetched on the session and cached for its life.

use std::collections::HashMap;
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;

use crate::Address32;
use crate::paging::{InvalidPage, MAX_PAGE_SIZE};
use crate::quote::TokenDecimals;
use crate::quote::{QuoteBuildError, RfqBinding};
use crate::types::ids::Decimals;
use crate::ws::types::{
    ClientMessage, GetTokensMessage, MarketDescriptor, RfqBroadcastMessage, ServerMessage,
    TokenInfo, TokensData,
};

use super::{ManagedWsHandle, SendAwaitError};

const TOKENS_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, thiserror::Error)]
pub enum BindRfqError {
    #[error(transparent)]
    Rfq(#[from] QuoteBuildError),
    #[error("mint {0} is not in the venue token list")]
    UnknownMint(Address32),
    #[error("token list request failed: {0}")]
    Tokens(#[from] SendAwaitError),
    #[error("token list request got {0:?}")]
    UnexpectedResponse(Arc<ServerMessage>),
    #[error(transparent)]
    Page(#[from] InvalidPage),
}

#[derive(Default)]
pub(crate) struct TokenBook {
    decimals: StdMutex<HashMap<Address32, Decimals>>,
    refresh: tokio::sync::Mutex<()>,
}

impl TokenBook {
    pub(super) fn observe(&self, tokens: &[TokenInfo]) {
        self.decimals
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .extend(tokens.iter().map(|token| (token.mint, token.decimals)));
    }

    fn market(&self, market: &MarketDescriptor) -> Result<TokenDecimals, Address32> {
        let known = self
            .decimals
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let get = |mint: &Address32| known.get(mint).copied().ok_or(*mint);
        Ok(TokenDecimals {
            underlying: get(&market.underlying_mint)?,
            quote: get(&market.quote_mint)?,
        })
    }
}

impl ManagedWsHandle {
    /// [`RfqBinding::from_broadcast`] at the market's mint decimals from the venue token list,
    /// which `/maker` and `/vault` sessions read before `Ready` and refresh from every `Tokens`
    /// frame. An unknown mint refreshes the list once, then is refused.
    ///
    /// # Errors
    /// See [`BindRfqError`].
    pub async fn bind_rfq(&self, rfq: &RfqBroadcastMessage) -> Result<RfqBinding, BindRfqError> {
        let decimals = self.market_decimals(&rfq.market_descriptor).await?;
        Ok(RfqBinding::from_broadcast(rfq, decimals)?)
    }

    /// The mint decimals of `market`, from the cached venue token list.
    ///
    /// # Errors
    /// See [`BindRfqError`].
    pub async fn market_decimals(
        &self,
        market: &MarketDescriptor,
    ) -> Result<TokenDecimals, BindRfqError> {
        if let Ok(decimals) = self.tokens.market(market) {
            return Ok(decimals);
        }
        let _refresh = self.tokens.refresh.lock().await;
        if let Ok(decimals) = self.tokens.market(market) {
            return Ok(decimals);
        }
        self.tokens.observe(&self.token_list().await?.tokens);
        self.tokens
            .market(market)
            .map_err(BindRfqError::UnknownMint)
    }

    async fn token_list(&self) -> Result<TokensData, BindRfqError> {
        crate::paging::fetch_all(
            |cursor| async move {
                let request = GetTokensMessage {
                    limit: MAX_PAGE_SIZE,
                    cursor,
                    request_id: uuid::Uuid::new_v4(),
                };
                let response = self
                    .send_await_ready(ClientMessage::GetTokens(request), TOKENS_TIMEOUT)
                    .await?;
                match &*response {
                    ServerMessage::Tokens(page) => Ok(page.clone()),
                    _ => Err(BindRfqError::UnexpectedResponse(response)),
                }
            },
            |page: &TokensData| page.next_cursor.as_deref(),
            |all: &mut TokensData, page| {
                all.tokens.extend(page.tokens);
                all.next_cursor = page.next_cursor;
            },
        )
        .await
    }
}

#[cfg(test)]
#[path = "tokens_tests.rs"]
mod tests;
