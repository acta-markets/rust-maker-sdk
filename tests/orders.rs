use acta_maker_sdk::orders::*;
use acta_maker_sdk::terms::ChainTerms;
use acta_maker_sdk::wire::{encode_base58, encode_hex};
use proptest::prelude::*;

#[test]
fn order_preimage_layout_is_stable() {
    let args = OrderPreimageArgs {
        program_id: [4u8; 32],
        is_taker_buy: false,
        market: [1u8; 32],
        terms: ChainTerms::physical(true, 42),
        quantity: 7,
        gross_price: 11,
        valid_until: 123,
        maker: [2u8; 32],
        taker: [3u8; 32],
        nonce: 999,
    };

    let preimage = build_order_preimage(&args);
    assert_eq!(preimage.len(), ORDER_PREIMAGE_LEN);
    assert_eq!(&preimage[0..4], &ORDER_DOMAIN_TAG);
    assert_eq!(u64::from_le_bytes(preimage[4..12].try_into().unwrap()), 0);
    assert_eq!(&preimage[12..44], &args.program_id);

    let base = 44usize;
    assert_eq!(preimage[base], 0);
    assert_eq!(preimage[base + 1], 1);
    assert_eq!(&preimage[base + 2..base + 34], &args.market);
    assert_eq!(
        u64::from_le_bytes(preimage[base + 34..base + 42].try_into().unwrap()),
        42
    );
    assert_eq!(
        u64::from_le_bytes(preimage[base + 42..base + 50].try_into().unwrap()),
        7
    );
    assert_eq!(
        u64::from_le_bytes(preimage[base + 50..base + 58].try_into().unwrap()),
        11
    );
    assert_eq!(
        u64::from_le_bytes(preimage[base + 58..base + 66].try_into().unwrap()),
        123
    );
    assert_eq!(&preimage[base + 66..base + 98], &args.maker);
    assert_eq!(&preimage[base + 98..base + 130], &args.taker);
    assert_eq!(
        u64::from_le_bytes(preimage[base + 130..base + 138].try_into().unwrap()),
        999
    );
}

#[test]
fn order_id_changes_when_nonce_changes() {
    let base = OrderPreimageArgs {
        program_id: [4u8; 32],
        is_taker_buy: false,
        market: [9u8; 32],
        terms: ChainTerms::physical(true, 1_000_000_000),
        quantity: 10_000_000,
        gross_price: 2_000_000_000,
        valid_until: 555,
        maker: [7u8; 32],
        taker: [5u8; 32],
        nonce: 1,
    };
    let alt = OrderPreimageArgs {
        nonce: 2,
        ..base.clone()
    };

    let h1 = compute_order_id(&base);
    let h2 = compute_order_id(&alt);
    assert_ne!(h1, h2);
}

#[test]
fn sign_and_verify_order_id() {
    let args = OrderPreimageArgs {
        program_id: [1u8; 32],
        is_taker_buy: false,
        market: [2u8; 32],
        terms: ChainTerms::physical(false, 1),
        quantity: 1,
        gross_price: 1,
        valid_until: 1,
        maker: [3u8; 32],
        taker: [4u8; 32],
        nonce: 42,
    };
    let order_id = compute_order_id(&args);

    let signing_key = [9u8; 32];
    let signature = sign_order_id_bytes(&order_id, &signing_key).unwrap();

    let verifying_key = ed25519_dalek::SigningKey::from_bytes(&signing_key).verifying_key();
    verify_order_id_signature_bytes(&order_id, &signature, &verifying_key.to_bytes()).unwrap();

    let order_id_hex = encode_hex(&order_id);
    let sig_b58 = encode_base58(&signature);
    let pubkey_b58 = encode_base58(&verifying_key.to_bytes());
    verify_order_id_signature_base58(&order_id_hex, &sig_b58, &pubkey_b58).unwrap();
}

#[test]
fn bytes_signer_from_keypair_validates_and_signs() {
    let mut keypair = [0u8; 64];
    keypair[0..32].copy_from_slice(&[9u8; 32]);
    let public = ed25519_dalek::SigningKey::from_bytes(&[9u8; 32])
        .verifying_key()
        .to_bytes();
    keypair[32..64].copy_from_slice(&public);
    let signer = BytesSigner::from_keypair(&keypair).unwrap();

    let order_id = [7u8; ORDER_ID_LEN];
    let signature = signer.sign_message(&order_id);
    verify_order_id_signature_bytes(&order_id, &signature, &signer.pubkey_bytes()).unwrap();
}

#[test]
fn bytes_signer_rejects_mismatched_public_half() {
    let mut keypair = [0u8; 64];
    keypair[0..32].copy_from_slice(&[9u8; 32]);
    keypair[32..64].copy_from_slice(&[7u8; 32]);

    assert!(matches!(
        BytesSigner::from_keypair(&keypair),
        Err(OrderError::KeypairPublicKeyMismatch)
    ));
}

#[test]
fn base58_keypair_signing_rejects_mismatched_public_half() {
    let mut keypair = [0u8; 64];
    keypair[0..32].copy_from_slice(&[9u8; 32]);
    keypair[32..64].copy_from_slice(&[7u8; 32]);

    assert!(matches!(
        sign_order_id_from_base58_keypair(&encode_hex(&[1u8; 32]), &encode_base58(&keypair)),
        Err(OrderError::KeypairPublicKeyMismatch)
    ));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    #[test]
    fn order_preimage_layout_prop(
        program_id in proptest::array::uniform32(any::<u8>()),
        is_taker_buy in any::<bool>(),
        is_put in any::<bool>(),
        market in proptest::array::uniform32(any::<u8>()),
        strike in any::<u64>(),
        quantity in any::<u64>(),
        gross_price in any::<u64>(),
        valid_until in any::<u64>(),
        maker in proptest::array::uniform32(any::<u8>()),
        taker in proptest::array::uniform32(any::<u8>()),
        nonce in any::<u64>(),
    ) {
        let args = OrderPreimageArgs {
            program_id,
            is_taker_buy,
            terms: ChainTerms::physical(is_put, strike),
            market,
            quantity,
            gross_price,
            valid_until,
            maker,
            taker,
            nonce,
        };

        let preimage = build_order_preimage(&args);
        prop_assert_eq!(preimage.len(), ORDER_PREIMAGE_LEN);
        prop_assert_eq!(&preimage[0..4], &ORDER_DOMAIN_TAG);
        prop_assert_eq!(u64::from_le_bytes(preimage[4..12].try_into().unwrap()), SOLANA_CHAIN_ID);

        let base = 44usize;
        prop_assert_eq!(preimage[base], if is_taker_buy { 1 } else { 0 });
        prop_assert_eq!(preimage[base + 1], u8::from(is_put));
        prop_assert_eq!(&preimage[base + 2..base + 34], &args.market);
        prop_assert_eq!(
            u64::from_le_bytes(preimage[base + 34..base + 42].try_into().unwrap()),
            strike
        );
        prop_assert_eq!(
            u64::from_le_bytes(preimage[base + 42..base + 50].try_into().unwrap()),
            quantity
        );
        prop_assert_eq!(
            u64::from_le_bytes(preimage[base + 50..base + 58].try_into().unwrap()),
            gross_price
        );
        prop_assert_eq!(
            u64::from_le_bytes(preimage[base + 58..base + 66].try_into().unwrap()),
            valid_until
        );
        prop_assert_eq!(&preimage[base + 66..base + 98], &args.maker);
        prop_assert_eq!(&preimage[base + 98..base + 130], &args.taker);
        prop_assert_eq!(
            u64::from_le_bytes(preimage[base + 130..base + 138].try_into().unwrap()),
            nonce
        );
    }

    #[test]
    fn order_id_changes_when_nonce_changes_prop(
        program_id in proptest::array::uniform32(any::<u8>()),
        is_taker_buy in any::<bool>(),
        is_put in any::<bool>(),
        market in proptest::array::uniform32(any::<u8>()),
        strike in any::<u64>(),
        quantity in any::<u64>(),
        gross_price in any::<u64>(),
        valid_until in any::<u64>(),
        maker in proptest::array::uniform32(any::<u8>()),
        taker in proptest::array::uniform32(any::<u8>()),
        nonce in 0u64..(u64::MAX - 1),
    ) {
        let base = OrderPreimageArgs {
            program_id,
            is_taker_buy,
            terms: ChainTerms::physical(is_put, strike),
            market,
            quantity,
            gross_price,
            valid_until,
            maker,
            taker,
            nonce,
        };
        let alt = OrderPreimageArgs {
            nonce: nonce + 1,
            ..base.clone()
        };

        let h1 = compute_order_id(&base);
        let h2 = compute_order_id(&alt);
        prop_assert_ne!(h1, h2);
    }
}

/// The contract's order vectors (`acta-contract/ts-sdk/fixtures`, copied byte for byte): every
/// valid layout's preimage and id; a type in the wrong layout never reproduces its bytes.
#[test]
fn order_preimages_match_the_contract_vectors() {
    let vectors: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/order_preimage_vectors.json")).unwrap();
    for vector in vectors.as_array().unwrap() {
        let a = &vector["args"];
        let number = |key: &str| a[key].as_str().unwrap().parse::<u64>().unwrap();
        let bytes = |key: &str| -> [u8; 32] {
            hex::decode(a[key].as_str().unwrap())
                .unwrap()
                .try_into()
                .unwrap()
        };
        let legs = match a["legs"].as_str() {
            Some(legs) => hex::decode(legs).unwrap().try_into().unwrap(),
            None => [0; 41],
        };
        let name = vector["name"].as_str().unwrap();
        let terms = ChainTerms::from_chain(
            u8::try_from(a["position_type"].as_u64().unwrap()).unwrap(),
            number("strike"),
            legs,
            u8::from(a["payer"] == 1),
        );
        let Ok(terms) = terms else {
            assert!(!vector["valid"].as_bool().unwrap(), "{name}");
            continue;
        };
        if number("chain_id") != SOLANA_CHAIN_ID {
            assert_eq!(name, "structure_changed_chain_program");
            continue;
        }
        let args = OrderPreimageArgs {
            program_id: bytes("program_id"),
            is_taker_buy: a["is_taker_buy"].as_bool().unwrap(),
            terms,
            market: bytes("market"),
            quantity: number("quantity"),
            gross_price: number("gross_price"),
            valid_until: number("valid_until"),
            maker: bytes("maker"),
            taker: bytes("taker"),
            nonce: number("nonce"),
        };
        let preimage = hex::encode(build_order_preimage(&args));
        if !vector["valid"].as_bool().unwrap() {
            assert_ne!(preimage, vector["preimage_hex"].as_str().unwrap(), "{name}");
            continue;
        }
        assert_eq!(preimage, vector["preimage_hex"].as_str().unwrap(), "{name}");
        assert_eq!(
            hex::encode(compute_order_id(&args)),
            vector["order_id"].as_str().unwrap(),
            "{name}"
        );
    }
}
