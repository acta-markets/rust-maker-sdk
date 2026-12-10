use super::*;

fn account(owner: Pubkey, data: Vec<u8>) -> Account {
    Account {
        lamports: 0,
        data,
        owner,
        executable: false,
        rent_epoch: 0,
    }
}

#[test]
fn position_layout_decodes_canonical_offsets() {
    let program_id = Pubkey::new_unique();
    let taker = Pubkey::new_unique();
    let maker = Pubkey::new_unique();
    let market = Pubkey::new_unique();
    let mut data = vec![0; POSITION_LEN];
    data[ACCOUNT_OFFSET_DISCRIMINATOR] = POSITION_DISCRIMINATOR;
    data[ACCOUNT_OFFSET_VERSION] = POSITION_VERSION;
    data[POSITION_OFFSET_POSITION_TYPE] = 1;
    data[POSITION_OFFSET_STATUS] = PositionStatus::Open as u8;
    data[POSITION_OFFSET_WRITER..POSITION_OFFSET_WRITER + 32].copy_from_slice(taker.as_ref());
    data[POSITION_OFFSET_HOLDER..POSITION_OFFSET_HOLDER + 32].copy_from_slice(maker.as_ref());
    data[POSITION_OFFSET_MARKET..POSITION_OFFSET_MARKET + 32].copy_from_slice(market.as_ref());
    data[POSITION_OFFSET_STRIKE..POSITION_OFFSET_STRIKE + 8].copy_from_slice(&7u64.to_le_bytes());
    data[POSITION_OFFSET_QUANTITY..POSITION_OFFSET_QUANTITY + 8]
        .copy_from_slice(&9u64.to_le_bytes());
    data[POSITION_OFFSET_ORDER_ID..POSITION_OFFSET_ORDER_ID + 32].fill(11);

    let position_data = data.clone();
    let position = PositionInfo::from_account(&account(program_id, data), &program_id).unwrap();
    assert_eq!(
        position.terms.position_type(),
        crate::terms::PositionType::CashSecuredPut
    );
    assert_eq!(position.status, PositionStatus::Open);
    assert_eq!(position.writer, taker);
    assert_eq!(position.holder, maker);
    assert_eq!(position.market_pda, market);
    assert_eq!(position.terms.strike(), 7);
    assert!(!position.taker_is_holder);
    let mut buy = account(program_id, position_data.clone());
    buy.data[5] = POSITION_FLAG_TAKER_BUY;
    let buy = PositionInfo::from_account(&buy, &program_id).unwrap();
    assert!(buy.taker_is_holder);
    assert_eq!(buy.flags, POSITION_FLAG_TAKER_BUY);
    assert_eq!(position.quantity, Quantity::new(9));
    assert_eq!(position.order_id, OrderId::new([11; 32]));
}

#[test]
fn account_codecs_reject_truncated_or_unknown_data() {
    let program_id = Pubkey::new_unique();
    let mut truncated = vec![0; POSITION_LEN - 1];
    truncated[ACCOUNT_OFFSET_DISCRIMINATOR] = POSITION_DISCRIMINATOR;
    truncated[ACCOUNT_OFFSET_VERSION] = POSITION_VERSION;
    assert!(matches!(
        PositionInfo::from_account(&account(program_id, truncated), &program_id),
        Err(ChainError::InvalidAccountData)
    ));
    let mut position = vec![0; POSITION_LEN];
    position[ACCOUNT_OFFSET_DISCRIMINATOR] = POSITION_DISCRIMINATOR;
    position[ACCOUNT_OFFSET_VERSION] = POSITION_VERSION;
    position[POSITION_OFFSET_STATUS] = 99;
    assert!(matches!(
        PositionInfo::from_account(&account(program_id, position), &program_id),
        Err(ChainError::UnknownPositionStatus(99))
    ));
    let mut market = vec![0; MARKET_LEN - 1];
    market[ACCOUNT_OFFSET_DISCRIMINATOR] = MARKET_DISCRIMINATOR;
    market[ACCOUNT_OFFSET_VERSION] = 1;
    assert!(matches!(
        MarketInfo::from_account(&account(program_id, market), &program_id),
        Err(ChainError::InvalidAccountData)
    ));
}

#[test]
fn account_codecs_reject_wrong_owner_type_and_uninitialized_data() {
    let program_id = Pubkey::new_unique();
    let wrong_owner = Pubkey::new_unique();
    let mut data = vec![0; POSITION_LEN];
    data[ACCOUNT_OFFSET_DISCRIMINATOR] = POSITION_DISCRIMINATOR;
    data[ACCOUNT_OFFSET_VERSION] = POSITION_VERSION;

    assert!(matches!(
        PositionInfo::from_account(&account(wrong_owner, data.clone()), &program_id),
        Err(ChainError::AccountOwnerMismatch { .. })
    ));

    data[ACCOUNT_OFFSET_DISCRIMINATOR] = MARKET_DISCRIMINATOR;
    assert!(matches!(
        PositionInfo::from_account(&account(program_id, data.clone()), &program_id),
        Err(ChainError::AccountDiscriminatorMismatch { .. })
    ));

    data[ACCOUNT_OFFSET_DISCRIMINATOR] = POSITION_DISCRIMINATOR;
    data[ACCOUNT_OFFSET_VERSION] = 0;
    assert!(matches!(
        PositionInfo::from_account(&account(program_id, data), &program_id),
        Err(ChainError::UninitializedAccount)
    ));
}

#[test]
fn market_layout_keeps_token_programs_distinct_from_oracles() {
    let program_id = Pubkey::new_unique();
    let underlying_program = Pubkey::new_unique();
    let quote_program = Pubkey::new_unique();
    let mut data = vec![0; MARKET_LEN];
    data[ACCOUNT_OFFSET_DISCRIMINATOR] = MARKET_DISCRIMINATOR;
    data[ACCOUNT_OFFSET_VERSION] = 2;
    data[MARKET_OFFSET_FLAGS + 1] = 0b0110;
    data[MARKET_OFFSET_EXPIRY..MARKET_OFFSET_EXPIRY + 8]
        .copy_from_slice(&1_700_000_000u64.to_le_bytes());
    data[MARKET_OFFSET_UNDERLYING_DECIMALS] = 9;
    data[MARKET_OFFSET_QUOTE_DECIMALS] = 6;
    data[MARKET_OFFSET_UNDERLYING_TOKEN_PROGRAM..MARKET_OFFSET_UNDERLYING_TOKEN_PROGRAM + 32]
        .copy_from_slice(underlying_program.as_ref());
    data[MARKET_OFFSET_QUOTE_TOKEN_PROGRAM..MARKET_OFFSET_QUOTE_TOKEN_PROGRAM + 32]
        .copy_from_slice(quote_program.as_ref());

    let market = MarketInfo::from_account(&account(program_id, data.clone()), &program_id).unwrap();
    assert!(market.position_types == 0b0110 && !market.is_finalized);
    assert_eq!(market.expiry_ts, 1_700_000_000);
    assert_eq!(market.underlying_decimals, Decimals::new(9));
    assert_eq!(market.quote_decimals, Decimals::new(6));
    assert_eq!(market.underlying_token_program_id, underlying_program);
    assert_eq!(market.quote_token_program_id, quote_program);

    let mut unknown_flag = data.clone();
    unknown_flag[MARKET_OFFSET_FLAGS] = 4;
    let mut no_types = data.clone();
    no_types[MARKET_OFFSET_FLAGS + 1] = 0;
    let mut unknown_type = data.clone();
    unknown_type[MARKET_OFFSET_FLAGS + 1] = 1 << 4;
    let mut next_version = data;
    next_version[ACCOUNT_OFFSET_VERSION] = 3;
    for data in [unknown_flag, no_types, unknown_type, next_version] {
        assert!(matches!(
            MarketInfo::from_account(&account(program_id, data), &program_id),
            Err(ChainError::InvalidAccountData)
        ));
    }
}

#[test]
fn a_version_1_market_decodes_at_its_kind_seeded_address() {
    let program_id = Pubkey::new_unique();
    let mut data = vec![0; MARKET_LEN];
    data[ACCOUNT_OFFSET_DISCRIMINATOR] = MARKET_DISCRIMINATOR;
    data[ACCOUNT_OFFSET_VERSION] = 1;
    data[MARKET_OFFSET_FLAGS] = 0b11;
    data[MARKET_OFFSET_EXPIRY..MARKET_OFFSET_EXPIRY + 8].copy_from_slice(&7u64.to_le_bytes());

    let market = MarketInfo::from_account(&account(program_id, data.clone()), &program_id).unwrap();
    assert_eq!(market.seeds, MarketSeeds::LegacyKind { is_put: true });
    assert!(market.is_finalized && market.position_types == 0);
    let (legacy, _) = Pubkey::find_program_address(
        &[b"market", &[0; 32], &[0; 32], &7u64.to_le_bytes(), &[1]],
        &program_id,
    );
    assert_eq!(market.address(&program_id), legacy);

    let mut opens = data;
    opens[MARKET_OFFSET_FLAGS + 1] = 1;
    assert!(matches!(
        MarketInfo::from_account(&account(program_id, opens), &program_id),
        Err(ChainError::InvalidAccountData)
    ));
}

#[test]
fn maker_layout_decodes_owner_and_quote_signer_only_from_the_program() {
    let program_id = Pubkey::new_unique();
    let owner = Pubkey::new_unique();
    let signer = Pubkey::new_unique();
    let mut data = vec![0; MAKER_LEN];
    data[ACCOUNT_OFFSET_DISCRIMINATOR] = MAKER_DISCRIMINATOR;
    data[ACCOUNT_OFFSET_VERSION] = 1;
    data[MAKER_OFFSET_OWNER..MAKER_OFFSET_OWNER + 32].copy_from_slice(owner.as_ref());
    data[MAKER_OFFSET_QUOTE_SIGNER..MAKER_OFFSET_QUOTE_SIGNER + 32]
        .copy_from_slice(signer.as_ref());
    assert_eq!(
        MakerInfo::from_account(&account(program_id, data.clone()), &program_id).unwrap(),
        MakerInfo {
            owner,
            quote_signer: signer
        }
    );
    assert!(matches!(
        MakerInfo::from_account(&account(Pubkey::new_unique(), data.clone()), &program_id),
        Err(ChainError::AccountOwnerMismatch { .. })
    ));
    data.push(0);
    assert!(matches!(
        MakerInfo::from_account(&account(program_id, data), &program_id),
        Err(ChainError::InvalidAccountData)
    ));
}

#[test]
fn global_config_decodes_only_the_current_checked_layout() {
    let program_id = Pubkey::new_unique();
    let hot_authority = Pubkey::new_unique();
    let mut data = vec![0; GLOBAL_CONFIG_LEN];
    data[ACCOUNT_OFFSET_DISCRIMINATOR] = GLOBAL_CONFIG_DISCRIMINATOR;
    data[ACCOUNT_OFFSET_VERSION] = ACCOUNT_VERSION;
    data[2] = 17;
    data[GLOBAL_CONFIG_OFFSET_FLAGS] = 1;
    data[GLOBAL_CONFIG_OFFSET_HOT_AUTHORITY..GLOBAL_CONFIG_OFFSET_HOT_AUTHORITY + 32]
        .copy_from_slice(hot_authority.as_ref());

    assert_eq!(
        GlobalConfigInfo::from_account(&account(program_id, data.clone()), &program_id).unwrap(),
        GlobalConfigInfo {
            hot_authority,
            bump: 17,
        }
    );

    let mut unknown_flag = data.clone();
    unknown_flag[GLOBAL_CONFIG_OFFSET_FLAGS] = 2;
    assert!(matches!(
        GlobalConfigInfo::from_account(&account(program_id, unknown_flag), &program_id),
        Err(ChainError::InvalidAccountData)
    ));
    let mut nonzero_padding = data.clone();
    nonzero_padding[GLOBAL_CONFIG_OFFSET_PAD0] = 1;
    assert!(matches!(
        GlobalConfigInfo::from_account(&account(program_id, nonzero_padding), &program_id),
        Err(ChainError::InvalidAccountData)
    ));
    let mut no_authority = data.clone();
    no_authority[GLOBAL_CONFIG_OFFSET_HOT_AUTHORITY..GLOBAL_CONFIG_OFFSET_HOT_AUTHORITY + 32]
        .fill(0);
    assert!(matches!(
        GlobalConfigInfo::from_account(&account(program_id, no_authority), &program_id),
        Err(ChainError::InvalidAccountData)
    ));
    data.push(0);
    assert!(matches!(
        GlobalConfigInfo::from_account(&account(program_id, data), &program_id),
        Err(ChainError::InvalidAccountData)
    ));
}

#[test]
fn closed_position_tombstone_decodes_without_reopening_the_position() {
    let program_id = Pubkey::new_unique();
    let mut data = vec![0; POSITION_LEN];
    data[ACCOUNT_OFFSET_DISCRIMINATOR] = POSITION_DISCRIMINATOR;
    data[ACCOUNT_OFFSET_VERSION] = POSITION_VERSION;
    data[POSITION_OFFSET_STATUS] = 5;
    data[POSITION_OFFSET_ORDER_ID..POSITION_OFFSET_ORDER_ID + 32].fill(7);
    let position = PositionInfo::from_account(&account(program_id, data), &program_id).unwrap();
    assert_eq!(position.status, PositionStatus::Closed);
    assert_eq!(position.order_id, OrderId::new([7; 32]));
}
