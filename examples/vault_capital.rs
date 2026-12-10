//! Run a vault's capital cycle from its governance or delegate key (`PROCESS_CAPITAL` and
//! `SET_DEPOSIT_WINDOW`): deposit windows, equity, withdrawals, deposits and finalization.
//! The operator key pays the fees.

#[allow(dead_code)]
mod common;

use std::time::Duration;

use acta_maker_sdk::chain::ChainClient;
use acta_maker_sdk::chain::vault::WindowPolicy;
use acta_maker_sdk::ws::types::{HelloData, OnDisconnect};
use acta_maker_sdk::{
    ACTA_PROGRAM_ID, Address32, CapitalCycle, ShapeSet, VaultOperatorClient, VaultOperatorConfig,
    WS_PROTOCOL_VERSION,
};
use solana_commitment_config::CommitmentConfig;
use solana_pubkey::Pubkey;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();
    let common::Config { signer, url, .. } = common::load()?;
    let vault_pda = std::env::var("ACTA_VAULT_PDA").map_err(|_| "set ACTA_VAULT_PDA")?;
    let rpc_url = match std::env::var("ACTA_RPC_URL") {
        Ok(url) => url,
        Err(std::env::VarError::NotPresent) => "https://api.devnet.solana.com".into(),
        Err(error) => return Err(error.into()),
    };
    let chain = ChainClient::new(
        &rpc_url,
        Pubkey::new_from_array(ACTA_PROGRAM_ID),
        CommitmentConfig::confirmed(),
    );
    let windows = WindowPolicy {
        reopen: true,
        deposit_window: Duration::from_secs(120),
        trading_window: Duration::from_secs(600),
    };

    let config = VaultOperatorConfig::new(
        ShapeSet::PHYSICAL,
        url,
        HelloData {
            protocol_version: WS_PROTOCOL_VERSION.to_string(),
            on_disconnect: OnDisconnect::KeepQuotes,
            client_name: "vault-capital".to_string(),
            client_version: "0.1.0".to_string(),
        },
        Address32::from_base58(&vault_pda)?,
        std::sync::Arc::new(signer),
    )
    .with_capital_cycle(CapitalCycle::new(chain, windows));

    let client = VaultOperatorClient::spawn(config)?;
    client.wait_until_ready().await?;
    tokio::signal::ctrl_c().await?;
    client.close().await?;
    Ok(())
}
