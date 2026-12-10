#[test]
fn paging_frames_round_trip() {
    let frames: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("fixtures/paging_wire.json")).unwrap();
    for frame in frames {
        let actual = if frame["type"].as_str().unwrap().starts_with("Get") {
            serde_json::to_value(
                serde_json::from_value::<acta_maker_sdk::ws::types::ClientMessage>(frame.clone())
                    .unwrap(),
            )
            .unwrap()
        } else {
            serde_json::to_value(
                serde_json::from_value::<acta_maker_sdk::ws::types::ServerMessage>(frame.clone())
                    .unwrap(),
            )
            .unwrap()
        };
        assert_eq!(actual, frame);
    }
}

#[test]
fn position_summary_amounts_are_quote_atoms() {
    use acta_maker_sdk::ws::types::ServerMessage;
    use acta_maker_sdk::{Balance, SignedAtoms};
    let frames: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("fixtures/paging_wire.json")).unwrap();
    let frame = frames
        .into_iter()
        .find(|frame| frame["type"] == "PositionSummary")
        .unwrap();
    let ServerMessage::PositionSummary(data) = serde_json::from_value(frame.clone()).unwrap()
    else {
        panic!("PositionSummary");
    };
    let summary = &data.summaries[0];
    assert_eq!(summary.premium_all_time, Balance::new(18_000_000));
    assert_eq!(summary.premium_30d, Balance::new(9_007_199_254_740_993));
    assert_eq!(summary.realized_pnl, SignedAtoms::new(-1_000_000));
    assert_eq!(summary.premium_paid_all_time, Balance::new(15_000_000));
    assert_eq!(summary.open_sold_collateral, Balance::new(300_000_000));
    assert_eq!(
        summary.open_sold_annualized_premium,
        Balance::new(9_000_000)
    );
    assert_eq!(summary.daily[0].premium, Balance::new(0));
    for (field, value) in [
        ("premium_all_time", serde_json::json!("-1")),
        ("premium_30d", serde_json::json!(5)),
        ("realized_pnl", serde_json::json!("1.5")),
        ("open_sold_collateral", serde_json::json!("-3")),
        ("open_sold_annualized_premium", serde_json::json!("")),
        ("premium_paid_all_time", serde_json::json!("+2")),
    ] {
        let mut bad = frame.clone();
        bad["data"]["summaries"][0][field] = value.clone();
        assert!(
            serde_json::from_value::<ServerMessage>(bad).is_err(),
            "{field} = {value}"
        );
    }
    let mut bad = frame;
    bad["data"]["summaries"][0]["daily"][0]["premium"] = serde_json::json!("-1");
    assert!(serde_json::from_value::<ServerMessage>(bad).is_err());
}
