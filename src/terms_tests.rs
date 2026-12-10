use super::*;
use crate::orders::{OrderPreimageArgs, compute_order_id};
use serde_json::Value;

const K: u64 = 1_000_000_000;

fn scale() -> Scale {
    Scale {
        quantity: Quantity::new(2_000_000),
        quote_decimals: Decimals::new(6),
        underlying_decimals: Decimals::new(6),
    }
}

fn lock(lock: Lock) -> Value {
    match lock {
        Lock::Quote(atoms) => serde_json::json!({"quote": atoms.to_string()}),
        Lock::Underlying(atoms) => serde_json::json!({"underlying": atoms.to_string()}),
    }
}

/// The server's `Terms::open` and order ids (`rust-backend`, copied byte for byte).
#[test]
fn open_order_vectors_match_the_server() {
    let vectors: Value =
        serde_json::from_str(include_str!("../tests/fixtures/open_order_vectors.json")).unwrap();
    let mut fee_above_gross = false;
    for vector in vectors.as_array().unwrap() {
        let input = &vector["input"];
        let expected = &vector["expected"];
        let name = input["name"].as_str().unwrap();
        let wire = serde_json::json!({"settlement": input["settlement"], "legs": input["legs"]});
        let terms = match serde_json::from_value::<Terms>(wire.clone()) {
            Ok(terms) => terms,
            Err(_) => {
                assert_eq!(expected["error"], "terms", "{name}");
                continue;
            }
        };
        assert_eq!(serde_json::to_value(terms).unwrap(), wire, "{name}");
        let collateral = serde_json::json!({
            "taker": lock(terms.collateral(scale()).unwrap()),
            "maker": lock(terms.maker_collateral(scale()).unwrap()),
        });
        assert_eq!(expected["collateral"], collateral, "{name}");
        let price: SignedPrice = serde_json::from_value(input["price"].clone()).unwrap();
        let open = match terms.open(price) {
            Ok(open) => open,
            Err(TermsError::PriceSign) => {
                assert_eq!(expected["error"], "sign", "{name}");
                continue;
            }
            Err(error) => {
                assert_eq!(error, TermsError::Premium, "{name}");
                assert_eq!(expected["error"], "admits", "{name}");
                continue;
            }
        };
        assert!(open.chain.admits(open.price), "{name}");
        let order_id = compute_order_id(&OrderPreimageArgs {
            program_id: [4; 32],
            is_taker_buy: open.taker_is_holder,
            terms: open.chain,
            market: [1; 32],
            quantity: scale().quantity.value(),
            gross_price: open.price,
            valid_until: 123,
            maker: [2; 32],
            taker: [3; 32],
            nonce: 999,
        });
        let rates = FeeRates::new(
            input["fees"]["premium_bps"].as_u64().unwrap() as u16,
            input["fees"]["volume_bps"].as_u64().unwrap() as u16,
        )
        .unwrap();
        let fee = terms.fee(price, scale(), rates).unwrap();
        assert_eq!(
            fee.net_premium,
            fee.gross_premium.saturating_sub(fee.protocol_fee),
            "{name}"
        );
        assert_eq!(
            fee.payer_premium,
            fee.gross_premium.max(fee.protocol_fee),
            "{name}"
        );
        fee_above_gross |= fee.protocol_fee > fee.gross_premium;
        let actual = serde_json::json!({
            "is_taker_buy": open.taker_is_holder,
            "position_type": open.chain.position_type as u8,
            "strike": open.chain.strike.to_string(),
            "legs": hex::encode(open.chain.legs),
            "payer": open.chain.payer as u8,
            "gross_price": open.price.to_string(),
            "order_id": hex::encode(order_id),
            "collateral": collateral,
            "fee": {
                "gross": fee.gross_premium.to_string(),
                "premium": expected["fee"]["premium"],
                "volume": expected["fee"]["volume"],
                "protocol": fee.protocol_fee.to_string(),
            },
        });
        assert_eq!(*expected, actual, "{name}");
        let chain = ChainTerms::from_chain(
            open.chain.position_type as u8,
            open.chain.strike,
            open.chain.legs,
            open.chain.payer as u8,
        )
        .unwrap();
        assert_eq!(chain.side(open.taker_is_holder).unwrap(), terms, "{name}");
    }
    assert!(fee_above_gross);
}

/// `price_bounds` is `open`'s rule in closed form: at and past each bound, on every server vector.
#[test]
fn price_bounds_match_open() {
    let vectors: Value =
        serde_json::from_str(include_str!("../tests/fixtures/open_order_vectors.json")).unwrap();
    for vector in vectors.as_array().unwrap() {
        let input = &vector["input"];
        let wire = serde_json::json!({"settlement": input["settlement"], "legs": input["legs"]});
        let Ok(terms) = serde_json::from_value::<Terms>(wire) else {
            continue;
        };
        let bounds = terms.price_bounds();
        for price in [
            bounds.min.saturating_sub(1),
            bounds.min,
            0,
            bounds.max,
            bounds.max.saturating_add(1),
        ] {
            assert_eq!(
                terms.open(SignedPrice(price)).is_ok(),
                bounds.contains(SignedPrice(price)),
                "{} at {price}",
                input["name"]
            );
        }
    }
}

fn atoms(value: &Value) -> u128 {
    value.as_str().unwrap().parse().unwrap()
}

fn quote_lock(lock: Lock) -> u128 {
    match lock {
        Lock::Quote(atoms) => u128::from(atoms),
        Lock::Underlying(_) => panic!("a quote lock"),
    }
}

fn admits_below(chain: &ChainTerms, payer: Payer, bound: u128) {
    let chain = ChainTerms { payer, ..*chain };
    let bound = u64::try_from(bound).unwrap();
    if let Some(below) = bound.checked_sub(1) {
        assert!(chain.admits(below));
    }
    assert!(!chain.admits(bound));
}

/// `acta-price`'s structure vectors (`acta-contract`, copied byte for byte).
#[test]
fn structure_vectors_match_the_program() {
    let vectors: Value =
        serde_json::from_str(include_str!("../tests/fixtures/structure_vectors.json")).unwrap();
    let scale = Scale {
        quantity: Quantity::new(
            vectors["scale"]["quantity"]
                .as_str()
                .unwrap()
                .parse()
                .unwrap(),
        ),
        quote_decimals: Decimals::new(vectors["scale"]["quote_decimals"].as_u64().unwrap() as u8),
        underlying_decimals: Decimals::new(
            vectors["scale"]["underlying_decimals"].as_u64().unwrap() as u8,
        ),
    };
    for vector in vectors["structures"].as_array().unwrap() {
        let name = vector["name"].as_str().unwrap();
        let legs: Vec<Leg> = vector["input"]
            .as_array()
            .unwrap()
            .iter()
            .map(|leg| {
                let kind = if leg["kind"] == "call" {
                    LegKind::Call
                } else {
                    LegKind::Put
                };
                Leg::new(
                    kind,
                    atoms(&leg["strike"]) as u64,
                    leg["ratio"].as_i64().unwrap() as i8,
                )
            })
            .collect();
        let holder = Terms::cash(&legs).unwrap();
        assert_eq!(hex::encode(holder.encode()), vector["encoded"], "{name}");
        let (holder_loss, writer_loss) = holder.worst_and_best();
        assert_eq!(writer_loss, atoms(&vector["losses"]["writer"]), "{name}");
        assert_eq!(holder_loss, atoms(&vector["losses"]["holder"]), "{name}");
        assert_eq!(
            quote_lock(holder.collateral(scale).unwrap()),
            atoms(&vector["collateral"]["holder"]),
            "{name}"
        );
        assert_eq!(
            quote_lock(holder.negate().collateral(scale).unwrap()),
            atoms(&vector["collateral"]["writer"]),
            "{name}"
        );
        for settlement in vector["settlements"].as_array().unwrap() {
            let price = atoms(&settlement["price"]) as u64;
            assert_eq!(
                holder.payoff(price).to_string(),
                settlement["payoff"].as_str().unwrap(),
                "{name}"
            );
        }
        let chain = ChainTerms::cash(&holder, Payer::Holder).unwrap();
        admits_below(&chain, Payer::Holder, writer_loss);
        admits_below(&chain, Payer::Writer, holder_loss);
    }
    for vector in vectors["collars"].as_array().unwrap() {
        let mut legs = [0; LEGS_BYTES];
        hex::decode_to_slice(vector["encoded"].as_str().unwrap(), &mut legs).unwrap();
        let chain = ChainTerms::from_chain(3, 0, legs, Payer::Holder as u8).unwrap();
        let holder = chain.side(true).unwrap();
        assert_eq!(holder.encode(), legs);
        assert_eq!(
            quote_lock(holder.collateral(scale).unwrap()),
            atoms(&vector["amounts"]["put_notional"])
        );
        assert_eq!(
            holder.negate().collateral(scale).unwrap(),
            Lock::Underlying(atoms(&vector["amounts"]["underlying"]) as u64)
        );
        assert!(chain.admits(u64::MAX));
        admits_below(&chain, Payer::Writer, atoms(&vector["put_strike"]));
    }
}

#[test]
fn wire_legs_sort_and_prices_are_canonical_strings() {
    let terms: Terms = serde_json::from_str(
        r#"{"settlement":"cash","legs":[{"kind":"call","strike":"120","ratio":-1},{"kind":"call","strike":"100","ratio":1}]}"#,
    )
    .unwrap();
    assert_eq!(terms.legs()[0].strike, Strike::new(100));
    for bad in [r#""05""#, r#""-0""#, r#""+5""#, "5", r#""""#, r#""1.5""#] {
        assert!(serde_json::from_str::<SignedPrice>(bad).is_err(), "{bad}");
    }
    assert_eq!(
        serde_json::from_str::<SignedPrice>(r#""-12""#).unwrap(),
        SignedPrice(-12)
    );
}

#[test]
fn value_prices_a_package_from_leg_marks() {
    let condor = Terms::cash(&[
        Leg::new(LegKind::Put, 80 * K, 1),
        Leg::new(LegKind::Put, 90 * K, -1),
        Leg::new(LegKind::Call, 110 * K, -1),
        Leg::new(LegKind::Call, 120 * K, 1),
    ])
    .unwrap();
    let mark = |leg: &Leg| match (leg.kind, leg.strike.value() / K) {
        (LegKind::Put, 80) => 1.0,
        (LegKind::Put, 90) => 2.5,
        (LegKind::Call, 110) => 3.0,
        _ => 1.25,
    };
    assert!((condor.value(mark) - (1.0 - 2.5 - 3.0 + 1.25)).abs() < 1e-12);
    assert_eq!(condor.negate().negate(), condor);
}

#[test]
fn f64_prices_round_the_exact_binary_value_in_the_asked_direction() {
    use Rounding::{Ceil, Floor};
    let both = |value| {
        (
            SignedPrice::from_f64(value, Floor),
            SignedPrice::from_f64(value, Ceil),
        )
    };
    let exact = Some(SignedPrice(-3_250_000_000));
    assert_eq!(both(-3.25), (exact, exact));
    // 0.1 is 0.1000000000000000055… in binary.
    assert_eq!(
        both(0.1),
        (
            Some(SignedPrice(100_000_000)),
            Some(SignedPrice(100_000_001))
        )
    );
    assert_eq!(both(1e-10), (Some(SignedPrice(0)), Some(SignedPrice(1))));
    assert_eq!(both(-1e-10), (Some(SignedPrice(-1)), Some(SignedPrice(0))));
    assert_eq!(both(-5e-324), (Some(SignedPrice(-1)), Some(SignedPrice(0))));
    assert_eq!(both(0.0), (Some(SignedPrice(0)), Some(SignedPrice(0))));
    assert_eq!(
        SignedPrice::from_f64(9.2e9, Floor),
        Some(SignedPrice(9_200_000_000_000_000_000))
    );
    for bad in [1e10, -1e10, f64::NAN, f64::INFINITY, 1e300] {
        assert_eq!(both(bad), (None, None), "{bad}");
    }
}

#[test]
fn clamp_moves_a_price_into_the_bounds() {
    let long_call = Terms::physical(&[Leg::new(LegKind::Call, 100 * K, 1)]).unwrap();
    let bounds = long_call.price_bounds();
    assert_eq!(bounds.clamp(SignedPrice(-5)), SignedPrice(1));
    assert_eq!(bounds.clamp(SignedPrice(7)), SignedPrice(7));
    let collar = Terms::physical(&[
        Leg::new(LegKind::Put, 90 * K, 1),
        Leg::new(LegKind::Call, 120 * K, -1),
    ])
    .unwrap();
    assert_eq!(
        collar.price_bounds().clamp(SignedPrice(i64::MAX)),
        SignedPrice(90 * K as i64 - 1)
    );
}

#[test]
fn fee_rates_are_at_most_whole() {
    assert_eq!(FeeRates::new(10_001, 0), Err(InvalidFeeRates));
    assert_eq!(FeeRates::new(0, 10_001), Err(InvalidFeeRates));
    let rates = FeeRates::new(10_000, 7).unwrap();
    assert_eq!((rates.premium_bps(), rates.volume_bps()), (10_000, 7));
}

#[test]
fn fees_follow_the_program() {
    let rates = FeeRates::new(1_000, 10).unwrap();
    // A single option pays the smaller of 10% of the premium and 0.1% of the strike notional.
    let call = Terms::physical(&[Leg::new(LegKind::Call, 100 * K, -1)]).unwrap();
    let fee = call
        .fee(SignedPrice(-(5 * K as i64)), scale(), rates)
        .unwrap();
    assert_eq!(
        fee,
        Fee {
            gross_premium: 10_000_000,
            protocol_fee: 200_000,
            net_premium: 9_800_000,
            payer_premium: 10_000_000,
        }
    );
    // A structure pays the volume fee on both sides' lock, whatever the premium.
    let spread = Terms::cash(&[
        Leg::new(LegKind::Call, 100 * K, 1),
        Leg::new(LegKind::Call, 120 * K, -1),
    ])
    .unwrap();
    let fee = spread.fee(SignedPrice(0), scale(), rates).unwrap();
    assert_eq!(
        (fee.gross_premium, fee.protocol_fee, fee.net_premium),
        (0, 40_000, 0)
    );
    // A collar pays it on the call notional.
    let collar = Terms::physical(&[
        Leg::new(LegKind::Put, 90 * K, 1),
        Leg::new(LegKind::Call, 120 * K, -1),
    ])
    .unwrap();
    assert_eq!(
        collar
            .fee(SignedPrice(K as i64), scale(), rates)
            .unwrap()
            .protocol_fee,
        240_000
    );
}

#[test]
fn shapes_and_markets() {
    let put_spread = Terms::cash(&[
        Leg::new(LegKind::Put, 80 * K, -1),
        Leg::new(LegKind::Put, 90 * K, 1),
    ])
    .unwrap();
    let collar = Terms::physical(&[
        Leg::new(LegKind::Put, 90 * K, 1),
        Leg::new(LegKind::Call, 120 * K, -1),
    ])
    .unwrap();
    assert_eq!(collar.taker_holds(), Some(false));
    assert_eq!(put_spread.taker_holds(), Some(true));
    let only_singles = ShapeSet::PHYSICAL;
    assert!(!only_singles.admits(&put_spread) && !only_singles.admits(&collar));
    assert!(ShapeSet::new(false, true, CashShapes::legs(1, 2, 1).unwrap()).admits(&put_spread));
}

#[test]
fn position_type_is_the_program_byte() {
    for byte in 0..=3u8 {
        assert_eq!(
            PositionType::try_from(byte).map(|kind| kind as u8),
            Ok(byte)
        );
    }
    assert_eq!(PositionType::try_from(4), Err(InvalidChainTerms));
}

#[test]
fn a_shape_set_bounds_cash_legs_and_ratio() {
    let cash = |legs: &[Leg]| Terms::cash(legs).unwrap();
    let put = cash(&[Leg::new(LegKind::Put, 100 * K, -1)]);
    let vertical = cash(&[
        Leg::new(LegKind::Call, 100 * K, -1),
        Leg::new(LegKind::Call, 120 * K, 1),
    ]);
    let ratio_two = cash(&[
        Leg::new(LegKind::Call, 100 * K, -1),
        Leg::new(LegKind::Call, 120 * K, 2),
        Leg::new(LegKind::Call, 140 * K, -1),
    ]);

    let verticals = ShapeSet::new(false, false, CashShapes::legs(2, 4, 1).unwrap());
    assert!(!verticals.admits(&put));
    assert!(verticals.admits(&vertical));
    assert!(!verticals.admits(&ratio_two));
    assert!(ShapeSet::new(false, false, CashShapes::legs(1, 3, 2).unwrap()).admits(&ratio_two));
    assert!(ShapeSet::ALL.admits(&put) && ShapeSet::ALL.admits(&ratio_two));
    assert!(!ShapeSet::PHYSICAL.admits(&put) && !ShapeSet::NONE.admits(&put));
    assert_eq!(ShapeSet::PHYSICAL.cash(), CashShapes::None {});

    for (min, max, ratio) in [
        (0, 2, 1),
        (3, 2, 1),
        (1, 5, 1),
        (1, 2, 0),
        (1, 2, 5),
        (0, 0, 0),
    ] {
        assert_eq!(
            CashShapes::legs(min, max, ratio),
            Err(InvalidShapeSet),
            "{min} {max} {ratio}"
        );
    }

    let json = serde_json::json!({"physical_single": true, "collar": false, "cash": {"type": "legs", "min_legs": 2, "max_legs": 4, "max_ratio": 1}});
    let parsed: ShapeSet = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(serde_json::to_value(parsed).unwrap(), json);
    let CashShapes::Legs(legs) = parsed.cash() else {
        panic!("legs")
    };
    assert_eq!(
        (legs.min_legs(), legs.max_legs(), legs.max_ratio()),
        (2, 4, 1)
    );
    let none =
        serde_json::json!({"physical_single": true, "collar": false, "cash": {"type": "none"}});
    let parsed: ShapeSet = serde_json::from_value(none.clone()).unwrap();
    assert_eq!(parsed, ShapeSet::PHYSICAL);
    assert_eq!(serde_json::to_value(parsed).unwrap(), none);
    for path in [
        &["physical_single"][..],
        &["collar"],
        &["cash"],
        &["cash", "type"],
        &["cash", "min_legs"],
        &["cash", "max_legs"],
        &["cash", "max_ratio"],
    ] {
        let mut missing = json.clone();
        let (field, parents) = path.split_last().unwrap();
        let mut at = &mut missing;
        for parent in parents {
            at = &mut at[*parent];
        }
        let _ = at.as_object_mut().unwrap().remove(*field);
        assert!(
            serde_json::from_value::<ShapeSet>(missing).is_err(),
            "{path:?}"
        );
    }
    let mut invalid = json;
    invalid["cash"]["max_ratio"] = 0.into();
    assert!(serde_json::from_value::<ShapeSet>(invalid).is_err());
}

/// Rows of the contract's `quote_atoms_floors_or_ceils_inside_the_decimals_table`.
#[test]
fn quote_atoms_matches_contract_rounding_and_decimals_table() {
    for (per_unit, quantity, quote_dec, underlying_dec, expected) in [
        (2_000_000_000, 1_000_000_000, 6, 9, Some(2_000_000)),
        (1_500_000_000, 10_000_000, 6, 6, Some(15_000_000)),
        (250_000_000, 4_000_000, 9, 6, Some(1_000_000_000)),
        (10_000_000, 3_500_000_000, 6, 9, Some(35_000)),
        (1, 1, 6, 9, Some(0)),
        (
            1_000_000_000_001,
            1_000_000_001,
            18,
            18,
            Some(1_000_000_001_001),
        ),
        (PRICE_SCALE, u64::MAX, 18, 18, Some(u64::MAX)),
        (u64::MAX, PRICE_SCALE + 1, 18, 18, None),
        (u64::MAX, u64::MAX, 18, 0, None),
        (u64::MAX, u64::MAX, 0, 18, Some(340_282_366_920)),
        (3, 7, 18, 9, Some(21)),
        (0, u64::MAX, 18, 0, Some(0)),
        (PRICE_SCALE, 1, 19, 0, None),
        (PRICE_SCALE, 1, 0, 19, None),
    ] {
        let scale = Scale {
            quantity: Quantity::new(quantity),
            quote_decimals: Decimals::new(quote_dec),
            underlying_decimals: Decimals::new(underlying_dec),
        };
        assert_eq!(
            quote_atoms(u128::from(per_unit), scale, false).ok(),
            expected,
            "{per_unit} x {quantity} @ quote {quote_dec} / underlying {underlying_dec}"
        );
    }
}
