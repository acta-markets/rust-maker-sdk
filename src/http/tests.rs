use std::io::{Read as _, Write as _};
use std::net::TcpListener;

use serde_json::Value;

use super::types::{MarketsResponse, TokensResponse, VaultPositionsResponse, VaultsResponse};
use super::types::{PositionClose, VaultStaging, VaultStatsState, VaultTvl};
use super::{
    HttpClient, HttpError, MarketFilter, TokenProgramKind, VaultExposure, VaultLeg,
    VaultPositionRole, VaultPositionStatus, Venue,
};
use crate::SignedAtoms;
use crate::ws::types::MarketStatus;
use crate::ws::types::TokenRole;

const VAULTS: &str = include_str!("../../tests/fixtures/http_vaults.json");
const EXPOSURE: &str = include_str!("../../tests/fixtures/http_exposure.json");
const MARKETS: &str = include_str!("../../tests/fixtures/http_markets.json");
const POSITIONS: &str = include_str!("../../tests/fixtures/http_vault_positions.json");
const VENUE: &str = include_str!("../../tests/fixtures/http_venue.json");
const TOKENS: &str = include_str!("../../tests/fixtures/http_tokens.json");

fn unix(seconds: u64) -> std::time::SystemTime {
    std::time::UNIX_EPOCH + std::time::Duration::from_secs(seconds)
}

fn round_trip<T: serde::de::DeserializeOwned + serde::Serialize>(json: &str) -> T {
    let decoded: T = serde_json::from_str(json).unwrap();
    let expected: Value = serde_json::from_str(json).unwrap();
    assert_eq!(serde_json::to_value(&decoded).unwrap(), expected);
    decoded
}

fn with_extra_fields(value: &mut Value) {
    match value {
        Value::Object(map) => {
            map.values_mut().for_each(with_extra_fields);
            let _ = map.insert("future_field".into(), 1.into());
        }
        Value::Array(items) => items.iter_mut().for_each(with_extra_fields),
        _ => {}
    }
}

fn ignores_extra_fields<T: serde::de::DeserializeOwned + serde::Serialize>(json: &str) {
    let expected: Value = serde_json::from_str(json).unwrap();
    let mut extended = expected.clone();
    with_extra_fields(&mut extended);
    let decoded: T = serde_json::from_value(extended).unwrap();
    assert_eq!(serde_json::to_value(&decoded).unwrap(), expected);
}

#[test]
fn responses_ignore_unknown_fields_at_every_level() {
    ignores_extra_fields::<VaultsResponse>(VAULTS);
    ignores_extra_fields::<VaultExposure>(EXPOSURE);
    ignores_extra_fields::<MarketsResponse>(MARKETS);
    ignores_extra_fields::<Venue>(VENUE);
    ignores_extra_fields::<TokensResponse>(TOKENS);
    ignores_extra_fields::<VaultPositionsResponse>(POSITIONS);
}

#[test]
fn vaults_round_trip_the_backend_shape() {
    let response: VaultsResponse = round_trip(VAULTS);
    let [full, minimal] = response.vaults.as_slice() else {
        panic!("two vaults");
    };
    assert_eq!(full.second_token_program, TokenProgramKind::Token2022);
    assert_eq!(full.phase, "active");
    assert_eq!(full.cap_limit, 1000);
    assert_eq!(
        full.tvl_usd,
        Some(VaultTvl {
            value_1e9: 18000,
            price_published_at: unix(1_702_600_050)
        })
    );
    let staging = full.staging.clone().expect("staged");
    assert_eq!(
        staging,
        VaultStaging {
            mint: staging.mint,
            from_leg: VaultLeg::Second,
            amount: 70,
            staged_at: unix(1_700_000_050),
            generation: 2,
        }
    );
    let VaultStatsState::Current {
        generation: Some(generation),
        ..
    } = &full.stats
    else {
        panic!("current stats with a generation");
    };
    assert_eq!(generation.started_at, Some(unix(1_700_000_100)));
    assert_eq!(generation.depositors, 11);
    assert_eq!(generation.premium[0].generation.paid, 7);
    assert_eq!(generation.premium[1].generation.paid, 2);
    assert_eq!(generation.fees.realized_fee_value, 6);
    let performance = &generation.performance;
    assert_eq!(performance.returns.d7, None);
    assert_eq!(
        performance.returns.d30.as_ref().map(|r| r.return_pct),
        Some(1.5)
    );
    assert_eq!(performance.apy_90d, None);
    assert_eq!(performance.losing_cycles, Some(1));
    assert_eq!(performance.cycles_completed, 4);
    let metadata = full.metadata.as_ref().expect("metadata");
    assert_eq!(
        (metadata.name.as_str(), metadata.twitter.as_deref()),
        ("SOL vault", Some("acta_markets"))
    );
    assert_eq!(metadata.featured, None);

    assert_eq!(minimal.active_expiry_ts, None);
    assert_eq!(minimal.metadata, None);
    assert_eq!(minimal.staging, None);
    assert_eq!(minimal.balances, None);
    assert_eq!(minimal.deposit_window_set_at, None);
    assert_eq!(minimal.cap_limit, 0);
    assert_eq!(minimal.tvl_usd, None);
    assert!(matches!(
        minimal.stats,
        VaultStatsState::Current {
            generation: None,
            ..
        }
    ));
}

#[test]
fn vault_exposure_round_trips_the_backend_shape() {
    let exposure: VaultExposure = round_trip(EXPOSURE);
    assert_eq!(exposure.as_of, unix(1_702_600_005));
    let [call, put, unpriced] = exposure.positions.as_slice() else {
        panic!("three positions");
    };
    assert_eq!(call.role, VaultPositionRole::Writer);
    assert!(call.moneyness.is_some_and(|m| m.itm));
    assert_eq!(call.intrinsic, Some(-20_000_000));
    assert_eq!(put.terms.legs()[0].kind, crate::LegKind::Put);
    assert_eq!(put.status, VaultPositionStatus::Funded);
    assert_eq!(unpriced.spot, None);
    assert_eq!(unpriced.decimals, None);
    assert_eq!(exposure.totals[0].outstanding_intrinsic, Some(-10_000_000));
    assert_eq!(exposure.totals[1].notional_at_strike, None);
}

#[test]
fn markets_round_trip_the_backend_shape() {
    let response: MarketsResponse = round_trip(MARKETS);
    let [finalized, active] = response.markets.as_slice() else {
        panic!("two markets");
    };
    assert_eq!(finalized.status, MarketStatus::Finalized);
    assert_eq!(
        finalized.settlement_price,
        Some(crate::types::Price::new(150_000_000_000))
    );
    assert_eq!(active.status, MarketStatus::Active);
    assert_eq!(active.settlement_price, None);
}

#[test]
fn venue_round_trips_the_backend_shape() {
    let venue: Venue = round_trip(VENUE);
    assert_eq!(venue.min_quote_validity_seconds, 60);
    assert_eq!(venue.max_rfq_timeout_seconds, 120);
    assert_eq!(venue.max_quotes_per_rfq, 50);
}

#[test]
fn tokens_round_trip_the_backend_shape() {
    let response: TokensResponse = round_trip(TOKENS);
    let [sol, usdc] = response.tokens.as_slice() else {
        panic!("two tokens");
    };
    let TokenRole::Underlying {
        strike_tick,
        quote_mints,
        ..
    } = &sol.role
    else {
        panic!("SOL is an underlying");
    };
    assert_eq!(strike_tick.value(), 500_000_000);
    assert_eq!(sol.oracle_feed_ids.len(), 1);
    assert_eq!(quote_mints, std::slice::from_ref(&usdc.mint));
    assert_eq!(usdc.symbol, "USDC");
    assert_eq!(usdc.role, TokenRole::Quote {});
}

#[test]
fn vault_positions_round_trip_the_backend_shape() {
    let response: VaultPositionsResponse = round_trip(POSITIONS);
    let [put, call] = response.positions.as_slice() else {
        panic!("two positions");
    };
    assert_eq!(put.role, VaultPositionRole::Writer);
    assert_eq!(put.terms.physical_single().unwrap().ratio, -1);
    assert_eq!(put.status, VaultPositionStatus::Funded);
    assert_eq!(call.role, VaultPositionRole::Holder);
    assert_eq!(
        (put.premium_atoms, call.premium_atoms),
        (SignedAtoms::new(-12_500_000), SignedAtoms::new(7))
    );
    assert!(matches!(
        call.close,
        PositionClose::Settled {
            settlement: crate::ws::types::PositionSettlement::Cash { settlement_price, received },
            ..
        } if received.quote == crate::types::ids::Balance::new(14)
            && settlement_price == crate::types::ids::Price::new(950)
    ));
    assert!(response.next_cursor.is_some());

    assert_eq!(
        call.collateral,
        crate::ws::types::Collateral::Quote {
            atoms: crate::types::ids::Balance::new(0)
        }
    );
    assert_eq!(call.terms.settlement(), crate::Settlement::Cash);

    let mut value: Value = serde_json::from_str(POSITIONS).unwrap();
    let _ = value["positions"][0]
        .as_object_mut()
        .unwrap()
        .remove("collateral");
    assert!(serde_json::from_value::<VaultPositionsResponse>(value).is_err());
}

#[test]
fn unknown_enum_values_are_rejected() {
    let mut value: Value = serde_json::from_str(VAULTS).unwrap();
    value["vaults"][0]["main_token_program"] = "token_2099".into();
    assert!(serde_json::from_value::<VaultsResponse>(value).is_err());
}

fn serve(responses: Vec<(&'static str, String)>) -> (String, std::thread::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/", listener.local_addr().unwrap());
    let handle = std::thread::spawn(move || {
        let mut paths = Vec::new();
        for (status, body) in responses {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0u8; 4096];
            let read = stream.read(&mut request).unwrap();
            let line = String::from_utf8_lossy(&request[..read]);
            paths.push(line.split_whitespace().nth(1).unwrap().to_string());
            let reply = format!(
                "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(reply.as_bytes()).unwrap();
        }
        paths
    });
    (base, handle)
}

#[tokio::test]
async fn client_reads_public_routes() {
    let vaults: Value = serde_json::from_str(VAULTS).unwrap();
    let detail = vaults["vaults"][1].to_string();
    let (base, server) = serve(vec![
        ("200 OK", VAULTS.to_string()),
        ("200 OK", detail),
        ("200 OK", MARKETS.to_string()),
        ("200 OK", TOKENS.to_string()),
        ("200 OK", VENUE.to_string()),
        ("200 OK", EXPOSURE.to_string()),
        (
            "404 Not Found",
            r#"{"error":"Vault not found"}"#.to_string(),
        ),
    ]);
    let client = HttpClient::new(base).unwrap();
    assert_eq!(client.vaults().await.unwrap().len(), 2);
    let vault = client.vault(crate::Address32::new([0; 32])).await.unwrap();
    assert_eq!(vault.metadata, None);
    assert_eq!(
        client
            .markets(&MarketFilter::default())
            .await
            .unwrap()
            .len(),
        2
    );
    let tokens = client.tokens().await.unwrap();
    assert_eq!(
        tokens[&crate::Address32::from_base58("So11111111111111111111111111111111111111112")
            .expect("valid fixture")]
            .symbol,
        "SOL"
    );
    assert_eq!(tokens.len(), 2);
    assert_eq!(client.venue().await.unwrap().settlement_buffer_seconds, 50);
    let exposure = client
        .vault_exposure(crate::Address32::new([0; 32]))
        .await
        .unwrap();
    assert_eq!(exposure.positions.len(), 3);
    let missing = client.vault(crate::Address32::new([0; 32])).await;
    assert!(matches!(
        missing,
        Err(HttpError::Status { status: 404, .. })
    ));
    assert_eq!(
        server.join().unwrap(),
        [
            "/api/v1/vaults?limit=200",
            "/api/v1/vaults/11111111111111111111111111111111",
            "/api/v1/markets?limit=200",
            "/api/v1/tokens?limit=200",
            "/api/v1/venue",
            "/api/v1/vaults/11111111111111111111111111111111/exposure?limit=200",
            "/api/v1/vaults/11111111111111111111111111111111",
        ]
    );
}

#[tokio::test]
async fn vault_positions_follow_the_cursor() {
    let mut last: Value = serde_json::from_str(POSITIONS).unwrap();
    last["positions"] = serde_json::json!([last["positions"][0].clone()]);
    last["next_cursor"] = Value::Null;
    let (base, server) = serve(vec![
        ("200 OK", POSITIONS.to_string()),
        ("200 OK", last.to_string()),
    ]);
    let client = HttpClient::new(base).unwrap();
    let positions = client
        .vault_positions(crate::Address32::new([0; 32]))
        .await
        .unwrap();
    assert_eq!(positions.len(), 3);
    let path = "/api/v1/vaults/11111111111111111111111111111111/positions?settled=false&limit=200";
    assert_eq!(
        server.join().unwrap(),
        [
            path.to_owned(),
            format!("{path}&cursor=412%3A3%3A1%3A7cVfgArCheMR6Cs4t6vz5rfnqd56vZq4ndaBrY5xkxXy"),
        ]
    );
}

#[tokio::test]
async fn reference_reads_revalidate_with_etag() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        let mut requests = Vec::new();
        for status in ["200 OK", "304 Not Modified"] {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0u8; 4096];
            let read = stream.read(&mut request).unwrap();
            requests.push(String::from_utf8_lossy(&request[..read]).to_lowercase());
            let body = if status == "200 OK" { MARKETS } else { "" };
            let reply = format!(
                "HTTP/1.1 {status}\r\netag: \"m1\"\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(reply.as_bytes()).unwrap();
        }
        requests
    });
    let client = HttpClient::new(base).unwrap();
    let filter = MarketFilter {
        active: Some(true),
        ..MarketFilter::default()
    };
    let first = client.markets(&filter).await.unwrap();
    let second = client.markets(&filter).await.unwrap();
    assert_eq!(first, second);
    let requests = server.join().unwrap();
    assert!(requests[0].starts_with("get /api/v1/markets?active=true&limit=200 http/"));
    assert!(!requests[0].contains("if-none-match"));
    assert!(requests[1].contains("if-none-match: \"m1\""));
}

#[test]
fn venue_requires_max_page_size() {
    let mut value: Value = serde_json::from_str(VENUE).unwrap();
    value.as_object_mut().unwrap().remove("max_page_size");
    assert!(serde_json::from_value::<Venue>(value).is_err());
}

#[tokio::test]
async fn vault_requests_page_at_the_route_maximum() {
    let row = |wallet: &str| {
        serde_json::json!({
            "wallet": wallet, "shares": "90", "created_at": 1, "transaction_signature": null,
        })
    };
    let (base, server) = serve(vec![
        (
            "200 OK",
            serde_json::json!({ "requests": [row("4vJ9JU1bJJE96FWSJKvHsmmFADCg4gpZQff4P3bkLKi")], "next_cursor": "c" }).to_string(),
        ),
        (
            "200 OK",
            serde_json::json!({ "requests": [row("3EKkiwNLWqoUbzFkPrmKbtUB4EweE6f4STzevYUmezeL")], "next_cursor": null }).to_string(),
        ),
    ]);
    let client = HttpClient::new(base).unwrap();
    let requests = client
        .vault_withdraw_requests(crate::Address32::new([0; 32]))
        .await
        .unwrap();
    assert_eq!(requests.len(), 2);
    let paths = server.join().unwrap();
    assert!(paths[0].ends_with("/withdraw-requests?limit=200"));
    assert!(paths[1].ends_with("/withdraw-requests?limit=200&cursor=c"));
}

#[tokio::test]
async fn vault_cycles_decode_a_running_cycle() {
    let cycle = serde_json::json!({
        "cycle_number": 4, "capital_generation": 0,
        "expiry_ts": 1793606400, "started_at": 1793520522, "share_price_start": "1028295748",
        "equity_start": "5141478741", "state": { "type": "running" },
        "positions_opened": 19, "positions_settled": 0,
        "performance_fee_assessed": "0", "management_fee_assessed": "0",
    });
    let (base, server) = serve(vec![(
        "200 OK",
        serde_json::json!({ "cycles": [cycle], "next_cursor": null }).to_string(),
    )]);
    let client = HttpClient::new(base).unwrap();
    let cycles = client
        .vault_cycles(crate::Address32::new([0; 32]))
        .await
        .unwrap();
    assert_eq!(cycles[0].positions_opened, 19);
    assert_eq!(cycles[0].state, super::types::CycleState::Running {});
    assert_eq!(server.join().unwrap().len(), 1);
}

#[test]
fn vault_obligations_decode_the_served_shape() {
    let body = serde_json::json!({
        "vault_pda": "9xQeWvG816bUx9EPjHmaT23yvVM2ZWbrrpZb9PusVFin",
        "projection_version": 42,
        "deposit_requests": {
            "total": 3,
            "requests": [{
                "wallet": "4Nd1mBQtrMJVYVfKf2PJy9NZUZdTAsp7D4xWLs4gDB4T",
                "amount": "1000000",
                "created_at": 10,
                "transaction_signature": null
            }],
            "next_cursor": "4Nd1mBQtrMJVYVfKf2PJy9NZUZdTAsp7D4xWLs4gDB4T"
        },
        "withdraw_requests": {"total": 0, "requests": [], "next_cursor": null},
        "unfunded_holdings": [{
            "position_pda": "9xQeWvG816bUx9EPjHmaT23yvVM2ZWbrrpZb9PusVFin",
            "order_id": "05".repeat(32),
            "market_pda": "4Nd1mBQtrMJVYVfKf2PJy9NZUZdTAsp7D4xWLs4gDB4T",
            "position_type": "covered_call",
            "strike": "150000000000",
            "quantity": "2000000000",
            "expiry_ts": 1_800_000_000_u64,
            "funding": {"mint": "4Nd1mBQtrMJVYVfKf2PJy9NZUZdTAsp7D4xWLs4gDB4T", "amount": "300000000"}
        }],
        "pending_updates": [{"kind": "second_leg", "activates_at": 99}]
    });
    let obligations: super::VaultObligations = serde_json::from_value(body).expect("decodes");
    assert_eq!(obligations.projection_version, 42);
    assert_eq!(obligations.deposit_requests.total, 3);
    assert_eq!(obligations.deposit_requests.requests[0].amount, 1_000_000);
    assert!(obligations.withdraw_requests.next_cursor.is_none());
    let holding = &obligations.unfunded_holdings[0];
    assert_eq!(holding.position_type, super::HoldingType::CoveredCall);
    assert_eq!(holding.funding.amount, 300_000_000);
    assert_eq!(
        obligations.pending_updates[0].kind,
        super::VaultUpdateKind::SecondLeg
    );
}

#[tokio::test]
async fn vault_swaps_page_at_the_server_maximum_of_100() {
    let (base, server) = serve(vec![(
        "200 OK",
        serde_json::json!({ "swaps": [], "next_cursor": null }).to_string(),
    )]);
    let client = HttpClient::new(base).unwrap();
    let swaps = client
        .vault_swaps(crate::Address32::new([0; 32]))
        .await
        .unwrap();
    assert!(swaps.is_empty());
    let paths = server.join().unwrap();
    assert!(paths[0].ends_with("/swaps?limit=100"), "{paths:?}");
}

#[test]
fn vault_swap_records_decode_both_kinds() {
    let body = serde_json::json!({
        "swaps": [
            {
                "id": "9",
                "kind": {"type": "closing_convert", "direction": "second_to_main"},
                "second_mint": "4Nd1mBQtrMJVYVfKf2PJy9NZUZdTAsp7D4xWLs4gDB4T",
                "actor": "9xQeWvG816bUx9EPjHmaT23yvVM2ZWbrrpZb9PusVFin",
                "amount_in": "6571427",
                "amount_out": "91146091",
                "created_at": 50,
                "transaction_signature": "sig"
            },
            {
                "id": "8",
                "kind": {"type": "stage", "leg": "second", "mint": "4Nd1mBQtrMJVYVfKf2PJy9NZUZdTAsp7D4xWLs4gDB4T", "generation": 2},
                "second_mint": "4Nd1mBQtrMJVYVfKf2PJy9NZUZdTAsp7D4xWLs4gDB4T",
                "actor": "9xQeWvG816bUx9EPjHmaT23yvVM2ZWbrrpZb9PusVFin",
                "amount_in": "1",
                "amount_out": "1",
                "created_at": 40,
                "transaction_signature": "sig2"
            }
        ],
        "next_cursor": null
    });
    let page: super::types::VaultSwapsResponse = serde_json::from_value(body).expect("decodes");
    assert_eq!(
        page.swaps[0].kind,
        super::VaultSwapRecordKind::ClosingConvert {
            direction: crate::types::VaultSwapDirection::SecondToMain
        }
    );
    assert_eq!(page.swaps[0].amount_out, 91_146_091);
    assert!(
        matches!(&page.swaps[1].kind, super::VaultSwapRecordKind::Stage(staging) if staging.generation == 2)
    );
}

#[tokio::test]
async fn vault_position_reads_one_row() {
    let row: Value = serde_json::from_str::<Value>(POSITIONS).unwrap()["positions"][0].clone();
    let (base, server) = serve(vec![("200 OK", row.to_string())]);
    let client = HttpClient::new(base).unwrap();
    let position = client
        .vault_position(
            crate::Address32::new([0; 32]),
            crate::Address32::new([0; 32]),
        )
        .await
        .unwrap();
    assert_eq!(serde_json::to_value(&position).unwrap(), row);
    assert_eq!(
        server.join().unwrap(),
        [
            "/api/v1/vaults/11111111111111111111111111111111/positions/11111111111111111111111111111111"
        ]
    );
}

#[test]
fn a_liquidated_vault_position_carries_the_fixing_and_received() {
    let close = serde_json::json!({
        "type": "liquidated",
        "closed_at": 12,
        "settlement_price": "950",
        "received": {"underlying": "0", "quote": "14"}
    });
    let parsed: PositionClose = serde_json::from_value(close.clone()).unwrap();
    assert!(matches!(
        parsed,
        PositionClose::Liquidated { settlement_price, received, .. }
            if settlement_price == crate::types::ids::Price::new(950)
                && received.quote == crate::types::ids::Balance::new(14)
    ));
    assert_eq!(serde_json::to_value(parsed).unwrap(), close);
    for field in ["settlement_price", "received"] {
        let mut missing = close.clone();
        let _ = missing.as_object_mut().unwrap().remove(field);
        assert!(
            serde_json::from_value::<PositionClose>(missing).is_err(),
            "{field}"
        );
    }
}
