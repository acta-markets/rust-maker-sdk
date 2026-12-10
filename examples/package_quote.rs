//! Quote any package: price it from per-leg marks, check the collateral you lock and the fee,
//! then sign one signed price per unit (positive: the taker pays). The SDK derives holder,
//! writer, payer and the order layout.

mod common;
#[path = "common/venue.rs"]
mod venue;

use acta_maker_sdk::ws::{client::WsClient, managed::normalize_maker_ws_url, types::*};
use acta_maker_sdk::{
    AtomicNonceGenerator, FeeRates, Leg, LegKind, Nonce, QuoteBuildError, QuoteExpiry, RfqBinding,
    Rounding, Scale, ShapeSet, SignedPrice, SignerLike, WS_PROTOCOL_VERSION,
};
use uuid::Uuid;

static NONCE_GEN: AtomicNonceGenerator = AtomicNonceGenerator::new();

/// Placeholder marks in quote tokens per underlying token. Use your own model.
fn mark(leg: &Leg, spot: f64) -> f64 {
    let strike = leg.strike.as_decimal();
    let intrinsic = match leg.kind {
        LegKind::Call => (spot - strike).max(0.0),
        LegKind::Put => (strike - spot).max(0.0),
    };
    intrinsic + 0.02 * spot
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let common::Config { signer, owner, url } = common::load()?;
    let owner = owner.ok_or("set ACTA_MAKER_OWNER to the registered maker owner")?;
    let maker_owner = acta_maker_sdk::Address32::from_base58(&owner)?;
    let venue = venue::load(&url).await?;
    let tokens = venue::client(&url)?.tokens().await?;
    let lifetime = std::time::Duration::from_secs(u64::from(venue.min_quote_validity_seconds) + 60);
    let mut client = WsClient::connect(&normalize_maker_ws_url(&url)).await?;

    client
        .send_hello(HelloData {
            protocol_version: WS_PROTOCOL_VERSION.to_string(),
            on_disconnect: OnDisconnect::CancelQuotes,
            client_name: "package-bot".to_string(),
            client_version: env!("CARGO_PKG_VERSION").to_string(),
        })
        .await?;

    let quoting = async {
        while let Some(msg) = client.next().await {
            match msg? {
                ServerMessage::Welcome(_) => {
                    client
                        .start_auth(acta_maker_sdk::Address32::from_base58(&owner)?)
                        .await?;
                }
                ServerMessage::AuthRequest(data) => {
                    acta_maker_sdk::ws::auth::validate_maker_auth_challenge(&data.challenge)?;
                    client
                        .auth_challenge(AuthChallengeData {
                            challenge: data.challenge.clone(),
                            signature: signer.sign_message_base58(data.challenge.as_bytes()),
                            pubkey: acta_maker_sdk::Address32::from_base58(&owner)?,
                        })
                        .await?;
                }
                ServerMessage::AuthSuccess(_) => {
                    client
                        .subscribe(SubscribeData {
                            shapes: ShapeSet::ALL,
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
                    let TokenProtocolFees::Quote {
                        premium_bps,
                        volume_bps,
                    } = quote_token.protocol_fees
                    else {
                        continue;
                    };
                    // Placeholder spot: the lowest strike. Use your own feed.
                    let spot = rfq.terms.legs()[0].strike.as_decimal();
                    // The taker's package, valued from its side, plus 2% edge on the spot.
                    let fair = rfq.terms.value(|leg| mark(leg, spot));
                    // Round up: the taker never pays less than the model asks. Then into the
                    // prices the program opens the package at.
                    let Some(price) = SignedPrice::from_f64(fair + 0.02 * spot, Rounding::Ceil)
                    else {
                        continue;
                    };
                    let price = rfq.terms.price_bounds().clamp(price);
                    let scale = Scale {
                        quantity: rfq.quantity,
                        quote_decimals: quote_token.decimals,
                        underlying_decimals: underlying.decimals,
                    };
                    let locked = rfq.terms.maker_collateral(scale)?;
                    let fee =
                        rfq.terms
                            .fee(price, scale, FeeRates::new(premium_bps, volume_bps)?)?;
                    let valid_until = QuoteExpiry::after(lifetime)
                        .ok_or("system clock is before the Unix epoch")?;
                    let decimals = acta_maker_sdk::TokenDecimals {
                        underlying: underlying.decimals,
                        quote: quote_token.decimals,
                    };
                    let quote = match RfqBinding::from_broadcast_for_program(
                        &rfq,
                        venue.program_id.into(),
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
                        // Past the market, or a price the program would not open.
                        Err(
                            QuoteBuildError::ValidUntilAfterMarketExpiry { .. }
                            | QuoteBuildError::Terms(_)
                            | QuoteBuildError::PremiumRoundsToZero { .. },
                        ) => continue,
                        Err(error) => return Err(error.into()),
                    };
                    println!(
                        "quote rfq={} price={} lock={locked:?} fee={}",
                        quote.rfq_id, quote.price.0, fee.protocol_fee,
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
