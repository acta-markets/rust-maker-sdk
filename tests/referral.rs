use acta_maker_sdk::{ReferralCode, ReferralCodeFormatError, TakerStatus, is_reserved};

#[test]
fn referral_code_normalizes_the_backend_format() {
    let code = ReferralCode::parse("  abc1 ").unwrap();
    assert_eq!(code.as_str(), "ABC1");
    assert_eq!(serde_json::to_string(&code).unwrap(), "\"ABC1\"");
}

#[test]
fn referral_code_rejects_invalid_length_and_charset() {
    assert!(matches!(
        ReferralCode::parse("abc"),
        Err(ReferralCodeFormatError::Length { .. })
    ));
    assert!(matches!(
        ReferralCode::parse("ABC-1"),
        Err(ReferralCodeFormatError::Charset)
    ));
}

#[test]
fn reserved_codes_match_case_insensitively() {
    assert!(is_reserved("admin"));
    assert!(!is_reserved("MAKER1"));
}

#[test]
fn taker_status_parses_the_wire_spelling() {
    assert_eq!(
        TakerStatus::try_from("active".to_string()).unwrap(),
        TakerStatus::Active
    );
    assert!(TakerStatus::try_from("ACTIVE".to_string()).is_err());
}

#[test]
fn referral_info_states_the_next_invite_slot() {
    use acta_maker_sdk::ServerMessage;
    use acta_maker_sdk::ws::types::InviteSlot;
    let info = |slot: serde_json::Value| {
        serde_json::json!({"type": "MyReferralInfo", "data": {
            "request_id": "00000000-0000-0000-0000-000000000001",
            "referral_code": "ABC1", "status": "active", "total_invited": 3,
            "invited_this_period": 1, "max_invites_per_period": 2, "next_slot": slot
        }})
    };
    for (wire, slot) in [
        (
            serde_json::json!({"type": "available"}),
            InviteSlot::Available {},
        ),
        (
            serde_json::json!({"type": "frees_in", "seconds": 60}),
            InviteSlot::FreesIn { seconds: 60 },
        ),
        (serde_json::json!({"type": "none"}), InviteSlot::None {}),
    ] {
        let frame = info(wire);
        let ServerMessage::MyReferralInfo(data) = serde_json::from_value(frame.clone()).unwrap()
        else {
            panic!("MyReferralInfo");
        };
        assert_eq!(data.next_slot, slot);
        assert_eq!(
            serde_json::to_value(ServerMessage::MyReferralInfo(data)).unwrap(),
            frame
        );
    }
    let mut legacy = info(serde_json::json!({"type": "available"}));
    let data = legacy["data"].as_object_mut().unwrap();
    let _ = data.remove("next_slot");
    let _ = data.insert("next_slot_frees_in_seconds".into(), 0.into());
    assert!(serde_json::from_value::<ServerMessage>(legacy).is_err());
}
