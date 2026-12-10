use acta_maker_sdk::ws::types::{ErrorAction, ServerError, WsErrorCode};

#[test]
fn error_actions_match_the_server_catalog() {
    let catalog: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/error_actions.json")).unwrap();
    for (code, action) in catalog["codes"].as_object().unwrap() {
        let code: WsErrorCode = serde_json::from_value(code.as_str().into()).unwrap();
        let action: ErrorAction = serde_json::from_value(action.clone()).unwrap();
        assert_eq!(code.action(), action, "{code:?}");
    }
    let mut served: Vec<&str> = catalog["codes"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    let mut known = <WsErrorCode as strum::VariantNames>::VARIANTS.to_vec();
    served.sort_unstable();
    known.sort_unstable();
    assert_eq!(known, served);
    for entry in catalog["typed"].as_array().unwrap() {
        let error: ServerError = serde_json::from_value(entry["error"].clone()).unwrap();
        let action: ErrorAction = serde_json::from_value(entry["action"].clone()).unwrap();
        assert_eq!(error.action(), action, "{}", entry["error"]);
    }
}
