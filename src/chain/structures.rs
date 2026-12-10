use crate::terms::PositionType;
use solana_instruction::{AccountMeta, Instruction};
use solana_pubkey::Pubkey;

use super::ix::{
    SYSTEM_PROGRAM_ID, TOKEN_2022_PROGRAM_ID, TOKEN_PROGRAM_ID,
    derive_associated_token_address as ata, position_pda,
};
use super::{ChainError, MarketInfo, PositionInfo, PositionStatus};

#[derive(Debug, Clone, Copy)]
pub struct CashSettleDestinations {
    pub writer: Pubkey,
    pub holder: Pubkey,
}

pub fn build_cash_settle_ix(
    program_id: Pubkey,
    settler: Pubkey,
    position: &PositionInfo,
    market: &MarketInfo,
) -> Result<Instruction, ChainError> {
    let quote_ata = |owner: &Pubkey| ata(owner, &market.quote_mint, &market.quote_token_program_id);
    build_cash_settle_ix_with_destinations(
        program_id,
        settler,
        position,
        market,
        CashSettleDestinations {
            writer: quote_ata(&position.writer),
            holder: quote_ata(&position.holder),
        },
    )
}

pub fn build_cash_settle_ix_with_destinations(
    program_id: Pubkey,
    settler: Pubkey,
    position: &PositionInfo,
    market: &MarketInfo,
    destinations: CashSettleDestinations,
) -> Result<Instruction, ChainError> {
    position
        .terms
        .side(true)
        .map_err(|_| ChainError::InvalidAccountData)?;
    if position.terms.position_type() != PositionType::Structure
        || position.flags & !7 != 0
        || position.flags2 != 0
        || position.flags3 != 0
        || position.status != PositionStatus::Open
        || !market.is_finalized
    {
        return Err(ChainError::InvalidSettlementState);
    }
    validate_token_programs(market)?;
    let market_pda = market.address(&program_id);
    if market_pda != position.market_pda {
        return Err(ChainError::Identity("position market"));
    }
    let position_pda = position_pda(&program_id, position.order_id.as_bytes());
    let quote_ata = |owner: &Pubkey| ata(owner, &market.quote_mint, &market.quote_token_program_id);
    // One owner on both sides may receive both amounts into one account.
    let shared = position.writer == position.holder && destinations.writer == destinations.holder;
    let unique = [
        position_pda,
        market_pda,
        quote_ata(&position_pda),
        SYSTEM_PROGRAM_ID,
        destinations.writer,
        destinations.holder,
    ];
    let unique = &unique[..unique.len() - usize::from(shared)];
    for (index, key) in unique.iter().enumerate() {
        if unique[..index].contains(key) {
            return Err(ChainError::Identity("distinct cash settlement accounts"));
        }
    }
    // A vault side settles only into its vault's canonical quote ATA, with the vault tail.
    let vaults: Vec<Pubkey> = [
        (1, position.writer, destinations.writer),
        (2, position.holder, destinations.holder),
    ]
    .into_iter()
    .filter(|(flag, ..)| position.flags & flag != 0)
    .map(|(_, owner, destination)| {
        if destination == quote_ata(&owner) {
            Ok(owner)
        } else {
            Err(ChainError::Identity(
                "vault structure destination must be the vault quote ATA",
            ))
        }
    })
    .collect::<Result<_, _>>()?;
    let tail = if vaults.is_empty() {
        Vec::new()
    } else {
        let mut tail = vec![
            AccountMeta::new_readonly(market.underlying_mint, false),
            AccountMeta::new_readonly(market.quote_mint, false),
        ];
        tail.extend(vaults.iter().map(|vault| AccountMeta::new(*vault, false)));
        tail
    };
    Ok(Instruction {
        program_id,
        data: vec![10, 0],
        accounts: vec![
            AccountMeta::new(settler, true),
            AccountMeta::new(position_pda, false),
            AccountMeta::new(market_pda, false),
            AccountMeta::new(quote_ata(&position_pda), false),
            AccountMeta::new_readonly(SYSTEM_PROGRAM_ID, false),
            AccountMeta::new(destinations.writer, false),
            AccountMeta::new(destinations.holder, false),
            AccountMeta::new_readonly(market.underlying_token_program_id, false),
            AccountMeta::new_readonly(market.quote_token_program_id, false),
        ]
        .into_iter()
        .chain(tail)
        .collect(),
    })
}

pub fn cash_settle_sequence(
    program_id: Pubkey,
    settler: Pubkey,
    position: &PositionInfo,
    market: &MarketInfo,
) -> Result<Vec<Instruction>, ChainError> {
    let settle = build_cash_settle_ix(program_id, settler, position, market)?;
    let mut ixs = Vec::with_capacity(3);
    for owner in [position.writer, position.holder] {
        let destination = ata(&owner, &market.quote_mint, &market.quote_token_program_id);
        ixs.push(super::ix::create_associated_token_account_idempotent_ix(
            &settler,
            &destination,
            &owner,
            &market.quote_mint,
            &market.quote_token_program_id,
        ));
    }
    ixs.push(settle);
    Ok(ixs)
}

fn validate_token_programs(market: &MarketInfo) -> Result<(), ChainError> {
    for program in [
        market.underlying_token_program_id,
        market.quote_token_program_id,
    ] {
        if program != TOKEN_PROGRAM_ID && program != TOKEN_2022_PROGRAM_ID {
            return Err(ChainError::InvalidAccountData);
        }
    }
    Ok(())
}
