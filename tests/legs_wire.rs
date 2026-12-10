use acta_maker_sdk::ws::types::{ClientMessage, ServerMessage};
use serde_json::Value;
use std::path::Path;

const STRUCTURES_WIRE: &[u8] = include_bytes!("fixtures/structures_wire.json");

fn frames() -> serde_json::Map<String, Value> {
    serde_json::from_slice(STRUCTURES_WIRE).expect("vendored backend wire fixture")
}

fn vault_frames() -> Vec<Value> {
    serde_json::from_slice(include_bytes!("fixtures/vault_wire.json"))
        .expect("vendored vault wire fixture")
}

#[test]
fn vault_order_status_and_failure_frames_round_trip() {
    for frame in vault_frames() {
        let parsed = serde_json::from_value::<ServerMessage>(frame.clone())
            .unwrap_or_else(|error| panic!("{}: {error}", frame["type"]));
        assert!(
            !matches!(parsed, ServerMessage::Unknown(_)),
            "{}",
            frame["type"]
        );
        assert_eq!(serde_json::to_value(parsed).expect("serializes"), frame);
    }
}

#[test]
fn backend_wire_frames_round_trip() {
    for (name, value) in frames() {
        let actual = match name.as_str() {
            "RfqRequest" | "PutRfqRequest" | "Quote" | "ReplaceQuote" | "CheckQuote"
            | "Subscribe" => serde_json::to_value(
                serde_json::from_value::<ClientMessage>(value.clone())
                    .expect("client fixture frame parses"),
            ),
            _ => serde_json::to_value(
                serde_json::from_value::<ServerMessage>(value.clone())
                    .expect("server fixture frame parses"),
            ),
        }
        .expect("fixture frame serializes");
        assert_eq!(actual, value, "{name}");
    }
}

#[test]
fn terms_are_required_and_bounded_on_every_client_frame() {
    let frames = frames();
    for name in ["RfqRequest", "Quote", "ReplaceQuote", "CheckQuote"] {
        let mut value = frames[name].clone();
        let _ = value["data"]
            .as_object_mut()
            .expect("fixture data object")
            .remove("terms");
        assert!(
            serde_json::from_value::<ClientMessage>(value).is_err(),
            "{name}.terms must be required"
        );
    }
    let mut unbounded = frames["RfqRequest"].clone();
    unbounded["data"]["terms"] = serde_json::json!({
        "settlement": "cash",
        "legs": [{"kind": "call", "strike": "100000000000", "ratio": 1}],
    });
    assert!(serde_json::from_value::<ClientMessage>(unbounded).is_err());
}

#[test]
fn vendored_vectors_match_their_sources_when_the_siblings_exist() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let backend = std::env::var_os("ACTA_BACKEND_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| root.join("../rust-backend"));
    let ws = backend.join("acta-ws-protocol/tests/fixtures");
    let http = backend.join("rfq-server/crates/server/tests/fixtures");
    let shared = backend.join("fixtures");
    for (vendored, source) in [
        (
            "open_order_vectors.json",
            ws.join("open_order_vectors.json"),
        ),
        (
            "order_preimage_vectors.json",
            ws.join("order_preimage_vectors.json"),
        ),
        ("paging_wire.json", ws.join("paging_wire.json")),
        ("structures_wire.json", ws.join("structures_wire.json")),
        ("required_fields.json", ws.join("required_fields.json")),
        ("vault_wire.json", ws.join("vault_wire.json")),
        ("error_actions.json", ws.join("error_actions.json")),
        ("http_markets.json", http.join("http_markets.json")),
        ("http_tokens.json", http.join("http_tokens.json")),
        ("http_venue.json", http.join("http_venue.json")),
        ("http_exposure.json", shared.join("http/http_exposure.json")),
        ("http_vaults.json", shared.join("http/http_vaults.json")),
        (
            "http_vault_positions.json",
            shared.join("http/http_vault_positions.json"),
        ),
        ("vault_served_tx.json", shared.join("vault_served_tx.json")),
        (
            "vault_served_buy_tx.json",
            shared.join("vault_served_buy_tx.json"),
        ),
        (
            "vault_served_taker_buy_tx.json",
            shared.join("vault_served_taker_buy_tx.json"),
        ),
        (
            "structure_vectors.json",
            root.join("../acta-contract/acta-price/tests/fixtures/structure_vectors.json"),
        ),
    ] {
        if source.is_file() {
            assert_eq!(
                std::fs::read(root.join("tests/fixtures").join(vendored)).unwrap(),
                std::fs::read(&source).unwrap(),
                "{vendored} differs from {}",
                source.display()
            );
        }
    }
}

#[test]
fn settlement_facts_follow_the_kind_of_position() {
    let frames = frames();
    let mut settled = frames["PendingPositions"].clone();
    settled["data"]["positions"][2]["state"]["outcome"] =
        serde_json::json!({"type": "settled", "is_otm": true});
    assert!(serde_json::from_value::<ServerMessage>(settled).is_err());
    let mut unfunded = frames["PendingPositions"].clone();
    unfunded["data"]["positions"][2]["state"]["outcome"] =
        serde_json::json!({"type": "not_exercised"});
    let parsed = serde_json::from_value::<ServerMessage>(unfunded.clone())
        .expect("not_exercised pending outcome");
    assert_eq!(serde_json::to_value(parsed).unwrap(), unfunded);
    let mut zone = frames["CollarPositions"].clone();
    zone["data"]["positions"][0]["state"]["settlement"]["zone"] = "above".into();
    assert!(serde_json::from_value::<ServerMessage>(zone).is_err());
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

#[test]
fn server_frames_ignore_unknown_fields_at_every_level() {
    const CLIENT: [&str; 6] = [
        "RfqRequest",
        "PutRfqRequest",
        "Quote",
        "ReplaceQuote",
        "CheckQuote",
        "Subscribe",
    ];
    let paging: Vec<Value> = serde_json::from_slice(include_bytes!("fixtures/paging_wire.json"))
        .expect("vendored paging fixture");
    let structures = frames();
    let vault = vault_frames();
    let server = structures
        .iter()
        .filter(|(name, _)| !CLIENT.contains(&name.as_str()))
        .map(|(_, frame)| frame)
        .chain(
            paging
                .iter()
                .filter(|frame| serde_json::from_value::<ClientMessage>((*frame).clone()).is_err()),
        )
        .chain(&vault);
    for frame in server {
        let mut extended = frame.clone();
        with_extra_fields(&mut extended);
        let parsed = serde_json::from_value::<ServerMessage>(extended)
            .unwrap_or_else(|error| panic!("{}: {error}", frame["type"]));
        assert_eq!(&serde_json::to_value(parsed).expect("serializes"), frame);
    }
}

#[test]
fn order_options_are_a_ladder_of_strikes_or_exact() {
    use acta_maker_sdk::ws::types::OrderOptions;
    let frames = frames();
    let ServerMessage::RfqCreated(created) =
        serde_json::from_value(frames["RfqCreated"].clone()).expect("fixture RfqCreated")
    else {
        panic!("RfqCreated");
    };
    let OrderOptions::Ladder { strikes } = created.order_options else {
        panic!("ladder");
    };
    assert_eq!(
        strikes
            .iter()
            .map(|strike| strike.value())
            .collect::<Vec<_>>(),
        [100_000_000_000, 105_000_000_000]
    );
    for options in [
        serde_json::json!({"type": "ladder"}),
        serde_json::json!({"type": "ladder", "strikes": [100]}),
        serde_json::json!([]),
    ] {
        let mut frame = frames["RfqBroadcast"].clone();
        frame["data"]["order_options"] = options.clone();
        assert!(
            serde_json::from_value::<ServerMessage>(frame).is_err(),
            "{options}"
        );
    }
}

fn key_paths(value: &Value, prefix: &mut Vec<String>, out: &mut Vec<Vec<String>>) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                prefix.push(key.clone());
                out.push(prefix.clone());
                key_paths(child, prefix, out);
                let _ = prefix.pop();
            }
        }
        Value::Array(items) => {
            for (index, child) in items.iter().enumerate() {
                prefix.push(index.to_string());
                key_paths(child, prefix, out);
                let _ = prefix.pop();
            }
        }
        _ => {}
    }
}

fn parses(frame: &Value) -> bool {
    serde_json::from_value::<ClientMessage>(frame.clone()).is_ok()
        || serde_json::from_value::<ServerMessage>(frame.clone()).is_ok()
}

/// Paths under `data` whose key can be dropped and the frame still parses.
fn optional_keys(frame: &Value) -> Vec<String> {
    let mut paths = Vec::new();
    key_paths(&frame["data"], &mut vec!["data".into()], &mut paths);
    paths
        .into_iter()
        .filter(|path| {
            let (key, head) = path.split_last().expect("non-empty path");
            let mut missing = frame.clone();
            let _ = missing
                .pointer_mut(&format!("/{}", head.join("/")))
                .and_then(Value::as_object_mut)
                .expect("parent object")
                .remove(key);
            parses(&missing)
        })
        .map(|path| path.join("."))
        .collect()
}

#[test]
fn every_key_of_every_fixture_frame_is_required() {
    let paging: Vec<Value> = serde_json::from_slice(include_bytes!("fixtures/paging_wire.json"))
        .expect("vendored paging fixture");
    let structures = frames();
    let vault = vault_frames();
    let optional: Vec<String> = structures
        .iter()
        .map(|(name, frame)| (name.clone(), frame))
        .chain(
            paging
                .iter()
                .chain(&vault)
                .map(|frame| (frame["type"].to_string(), frame)),
        )
        .flat_map(|(name, frame)| {
            optional_keys(frame)
                .into_iter()
                .map(move |path| format!("{name} {path}"))
        })
        .collect();
    assert!(optional.is_empty(), "{optional:#?}");
}
