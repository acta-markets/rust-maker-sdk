use std::time::Duration;

use super::super::{ManagedCommand, ManagedWsHandle, ManagedWsState};
use super::BindRfqError;
use crate::orders::SignerLike;
use crate::quote::tests::{broadcast, covered_call};
use crate::types::ids::Decimals;
use crate::ws::types::{ServerMessage, TokenInfo, TokensData};
use crate::{Address32, Nonce, QuoteExpiry, SignedPrice, TokenDecimals};

fn tokens(mints: &[([u8; 32], u8)]) -> Vec<TokenInfo> {
    #[derive(serde::Deserialize)]
    struct Fixture {
        tokens: Vec<TokenInfo>,
    }
    let fixture: Fixture =
        serde_json::from_str(include_str!("../../../tests/fixtures/http_tokens.json")).unwrap();
    mints
        .iter()
        .map(|&(mint, decimals)| TokenInfo {
            mint: Address32::new(mint),
            decimals: Decimals(decimals),
            ..fixture.tokens[0].clone()
        })
        .collect()
}

async fn answer(commands: &mut tokio::sync::mpsc::Receiver<ManagedCommand>, list: Vec<TokenInfo>) {
    match commands.recv().await.unwrap() {
        ManagedCommand::SendAwait { message, tx, .. } => {
            let crate::ws::types::ClientMessage::GetTokens(request) =
                serde_json::from_str(message.as_str()).unwrap()
            else {
                panic!("expected GetTokens");
            };
            tx.send(Ok(std::sync::Arc::new(ServerMessage::Tokens(TokensData {
                next_cursor: None,
                request_id: request.request_id,
                tokens: list,
            }))))
            .unwrap();
        }
        ManagedCommand::Send { .. } => panic!("expected a request"),
    }
}

fn ready() -> (ManagedWsHandle, tokio::sync::mpsc::Receiver<ManagedCommand>) {
    let (handle, commands) = ManagedWsHandle::test_handle(4, 4);
    handle.inject_state(ManagedWsState::Ready {
        connection_epoch: 1,
    });
    (handle, commands)
}

#[tokio::test]
async fn bind_rfq_takes_market_decimals_from_the_token_list_once() {
    let (handle, mut commands) = ready();
    let rfq = broadcast(covered_call(100), crate::ws::types::OrderOptions::Exact {});
    let bind = {
        let handle = handle.clone();
        let rfq = rfq.clone();
        tokio::spawn(async move { handle.bind_rfq(&rfq).await })
    };
    answer(&mut commands, tokens(&[([1; 32], 0), ([2; 32], 6)])).await;
    let binding = bind.await.unwrap().unwrap();
    assert_eq!(
        binding.decimals(),
        TokenDecimals {
            underlying: Decimals(0),
            quote: Decimals(6),
        }
    );
    let signer = crate::BytesSigner::from_secret([3; 32]);
    let window = crate::QuoteWindow {
        min_quote_validity: Duration::ZERO,
        settlement_buffer: Duration::ZERO,
    };
    let signed = binding
        .quote(
            window,
            SignedPrice(-1_000_000_000),
            QuoteExpiry::from_unix_seconds(1_999_999_999),
            Nonce::new(1),
        )
        .sign(Address32::new(signer.pubkey_bytes()), &signer);
    assert!(signed.is_ok(), "{signed:?}");

    tokio::time::timeout(Duration::from_secs(1), handle.bind_rfq(&rfq))
        .await
        .unwrap()
        .unwrap();
    assert!(commands.try_recv().is_err());
}

#[tokio::test]
async fn bind_rfq_refuses_a_mint_still_unknown_after_a_refresh() {
    let (handle, mut commands) = ready();
    let rfq = broadcast(covered_call(100), crate::ws::types::OrderOptions::Exact {});
    let bind = {
        let handle = handle.clone();
        tokio::spawn(async move { handle.bind_rfq(&rfq).await })
    };
    answer(&mut commands, tokens(&[([2; 32], 6)])).await;
    assert!(matches!(
        bind.await.unwrap(),
        Err(BindRfqError::UnknownMint(mint)) if mint == Address32::new([1; 32])
    ));
}
