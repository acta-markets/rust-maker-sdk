//! Subscribe to RFQs and submit signed quotes.

mod common;
#[path = "common/venue.rs"]
mod venue;

use acta_maker_sdk::ws::{client::WsClient, managed::normalize_maker_ws_url, types::*};
use acta_maker_sdk::{
    AtomicNonceGenerator, Nonce, QuoteBuildError, QuoteExpiry, RfqBinding, SignedPrice, SignerLike,
    WS_PROTOCOL_VERSION,
};
use uuid::Uuid;

static NONCE_GEN: AtomicNonceGenerator = AtomicNonceGenerator::new();

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let common::Config { signer, owner, url } = common::load()?;
    let owner = owner.ok_or("set ACTA_MAKER_OWNER to the registered maker owner")?;
    let maker_owner = acta_maker_sdk::Address32::from_base58(&owner)?;
    let venue = venue::load(&url).await?;
    let tokens = venue::client(&url)?.tokens().await?;
    let lifetime = std::time::Duration::from_secs(u64::from(venue.min_quote_validity_seconds) + 60);
    let mut client = WsClient::connect(&normalize_maker_ws_url(&url)).await?;

    let hello = HelloData {
        protocol_version: WS_PROTOCOL_VERSION.to_string(),
        on_disconnect: acta_maker_sdk::ws::types::OnDisconnect::CancelQuotes,
        client_name: "maker-bot".to_string(),
        client_version: env!("CARGO_PKG_VERSION").to_string(),
    };
    client.send_hello(hello.clone()).await?;

    let quoting = async {
        while let Some(msg) = client.next().await {
            match msg? {
                ServerMessage::Welcome(_) => {
                    client
                        .start_auth(acta_maker_sdk::Address32::from_base58(&owner.clone())?)
                        .await?;
                }
                ServerMessage::AuthRequest(data) => {
                    acta_maker_sdk::ws::auth::validate_maker_auth_challenge(&data.challenge)?;
                    client
                        .auth_challenge(AuthChallengeData {
                            challenge: data.challenge.clone(),
                            signature: signer.sign_message_base58(data.challenge.as_bytes()),
                            pubkey: acta_maker_sdk::Address32::from_base58(&owner.clone())?,
                        })
                        .await?;
                }
                ServerMessage::AuthSuccess(_) => {
                    client
                        .subscribe(SubscribeData {
                            shapes: acta_maker_sdk::ShapeSet::ALL,
                            request_id: Uuid::new_v4(),
                            channels: vec![WsChannel::Rfqs],
                            underlying_mints: MintScope::All {},
                            quote_mints: MintScope::All {},
                        })
                        .await?;
                }
                ServerMessage::RfqBroadcast(rfq) => {
                    let (Some(underlying), Some(quote_token)) = (
                        tokens.get(&rfq.market_descriptor.underlying_mint),
                        tokens.get(&rfq.market_descriptor.quote_mint),
                    ) else {
                        continue;
                    };
                    let valid_until = QuoteExpiry::after(lifetime)
                        .ok_or("system clock is before the Unix epoch")?;
                    // A raw socket has no token cache: a managed client's `bind_rfq` looks these up.
                    let decimals = acta_maker_sdk::TokenDecimals {
                        underlying: underlying.decimals,
                        quote: quote_token.decimals,
                    };
                    let price = SignedPrice(if rfq.terms.taker_holds() == Some(true) {
                        1_000_000_000
                    } else {
                        -1_000_000_000
                    });
                    let quote = match RfqBinding::from_broadcast_for_program(
                        &rfq,
                        acta_maker_sdk::ACTA_PROGRAM_ID,
                        decimals,
                    )?
                    .quote(
                        &venue,
                        price,
                        valid_until,
                        Nonce::new(NONCE_GEN.next_u64()?),
                    )
                    .sign(maker_owner, &signer)
                    {
                        Ok(quote) => quote,
                        Err(
                            QuoteBuildError::ValidUntilAfterMarketExpiry { .. }
                            | QuoteBuildError::Terms(_)
                            | QuoteBuildError::PremiumRoundsToZero { .. },
                        ) => continue,
                        Err(error) => return Err(error.into()),
                    };

                    println!(
                        "submitting quote rfq={} terms={:?}",
                        quote.rfq_id, quote.terms
                    );
                    client.quote(quote).await?;
                }
                ServerMessage::AuthError(error) => return Err(format!("{error:?}").into()),
                ServerMessage::VersionMismatch(error) => return Err(error.message.into()),
                ServerMessage::Error(error) => return Err(format!("{error:?}").into()),
                other => println!("server: {other:?}"),
            }
        }
        Ok::<(), Box<dyn std::error::Error>>(())
    };
    let result = tokio::select! {
        result = quoting => result,
        _ = tokio::signal::ctrl_c() => Ok(()),
    };
    if let Err(error) = client.cancel_all_quotes(QueryFilter::All {}).await {
        eprintln!("cancel all quotes failed: {error}");
    }
    client.close().await?;
    result
}
