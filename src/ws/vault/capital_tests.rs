use std::sync::Arc;
use std::time::Duration;

use solana_account::Account;
use solana_pubkey::Pubkey;

use super::Crank;
use crate::chain::ChainClient;
use crate::chain::vault::{
    CapitalAction, CapitalStep, VaultAccount, VaultManager, WindowPolicy, WindowTracker,
};
use crate::orders::{BytesSigner, SignerLike};

const PROGRAM: Pubkey = Pubkey::new_from_array(crate::ACTA_PROGRAM_ID);

fn open_vault() -> Vec<u8> {
    let mut data = vec![0; VaultAccount::LEN];
    data[..2].copy_from_slice(&[9, 1]);
    data[12..16].copy_from_slice(&2u32.to_le_bytes());
    data[16..48].copy_from_slice(&[7; 32]);
    data[144..176].copy_from_slice(&[8; 32]);
    data[176..208].copy_from_slice(&[1; 32]);
    data[208..240].copy_from_slice(&[2; 32]);
    data[240..272].copy_from_slice(&[3; 32]);
    data
}

#[tokio::test]
async fn a_pass_closes_an_expired_deposit_window_signed_by_the_operator() {
    let mut pending = open_vault();
    pending[320..324].copy_from_slice(&3u32.to_le_bytes());
    pending[324..328].copy_from_slice(&1u32.to_le_bytes());
    for data in [open_vault(), pending] {
        closes_deposits(data).await;
    }
}

/// The ledger holds no price routes: closing the window never reads them.
async fn closes_deposits(data: Vec<u8>) {
    let operator: Arc<dyn SignerLike + Send + Sync> = Arc::new(BytesSigner::from_secret([5; 32]));
    let operator_key = Pubkey::new_from_array(operator.pubkey_bytes());
    let manager =
        VaultManager::from_vault(PROGRAM, operator_key, &VaultAccount::parse(&data).unwrap())
            .unwrap();
    let vault = manager.addresses.vault;
    let (chain, sent) = ChainClient::with_ledger(
        PROGRAM,
        [(
            vault,
            Account {
                lamports: 1,
                data,
                owner: PROGRAM,
                executable: false,
                rent_epoch: 0,
            },
        )],
    );
    let crank = Crank::new(
        Arc::new(chain),
        WindowPolicy {
            reopen: true,
            deposit_window: Duration::ZERO,
            trading_window: Duration::from_secs(600),
        },
        vault,
        Arc::clone(&operator),
    );

    let action = crank.pass(&mut WindowTracker::default()).await.unwrap();

    assert_eq!(
        action,
        Some(CapitalAction::Step(CapitalStep::CloseDeposits))
    );
    let sent = sent.lock().unwrap();
    assert_eq!(sent.len(), 1);
    let (signature, message) = (&sent[0][1..65], &sent[0][65..]);
    assert_eq!(sent[0][0], 1);
    let key = ed25519_dalek::VerifyingKey::from_bytes(&operator.pubkey_bytes()).unwrap();
    let signature = ed25519_dalek::Signature::from_slice(signature).unwrap();
    assert!(key.verify_strict(message, &signature).is_ok());
    assert_eq!(&message[4..36], operator_key.as_ref());
    let expected = manager.set_accepting_deposits(false);
    let contains = |needle: &[u8]| message.windows(needle.len()).any(|w| w == needle);
    assert!(contains(expected.program_id.as_ref()) && contains(&expected.data));
}
