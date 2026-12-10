use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use sha2::{Digest, Sha256};
use thiserror::Error;
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::signing::sign_verified;
use crate::terms::{ChainTerms, LEGS_BYTES};
use crate::wire::{WireError, decode_base58_32, decode_base58_64, encode_base58, encode_hex};
use crate::{AsyncSignerLike, SigningError};

pub const ORDER_ID_LEN: usize = 32;
pub const ORDER_DOMAIN_TAG: [u8; 4] = *b"ACTA";

/// tag(4) chain_id(8) program_id(32) is_taker_buy(1) position_type(1) market(32) strike(8)
/// quantity(8) gross_price(8) valid_until(8) maker(32) taker(32) nonce(8).
pub const ORDER_PREIMAGE_LEN: usize = 182;

/// Synchronous order signer.
pub trait SignerLike {
    fn pubkey_bytes(&self) -> [u8; 32];
    fn sign_message(&self, msg: &[u8]) -> [u8; 64];

    fn pubkey_base58(&self) -> String {
        encode_base58(&self.pubkey_bytes())
    }

    fn sign_message_base58(&self, msg: &[u8]) -> String {
        encode_base58(&self.sign_message(msg))
    }
}

/// In-memory Ed25519 signer. Secret material is zeroized on drop.
#[derive(Clone)]
pub struct BytesSigner {
    signing_key: SigningKey,
    pubkey: [u8; 32],
}

impl Zeroize for BytesSigner {
    fn zeroize(&mut self) {
        let _ = std::mem::replace(&mut self.signing_key, SigningKey::from_bytes(&[0u8; 32]));
    }
}

impl ZeroizeOnDrop for BytesSigner {}

impl BytesSigner {
    pub fn from_secret(mut secret: [u8; 32]) -> Self {
        let signing_key = SigningKey::from_bytes(&secret);
        let pubkey = signing_key.verifying_key().to_bytes();
        secret.zeroize();
        Self {
            signing_key,
            pubkey,
        }
    }

    pub fn from_keypair(keypair: &[u8; 64]) -> Result<Self, OrderError> {
        let mut secret = [0u8; 32];
        secret.copy_from_slice(&keypair[0..32]);
        let signer = Self::from_secret(secret);
        secret.zeroize();

        if signer.pubkey != keypair[32..64] {
            return Err(OrderError::KeypairPublicKeyMismatch);
        }

        Ok(signer)
    }
}

impl SignerLike for BytesSigner {
    fn pubkey_bytes(&self) -> [u8; 32] {
        self.pubkey
    }

    fn sign_message(&self, msg: &[u8]) -> [u8; 64] {
        let signature: Signature = self.signing_key.sign(msg);
        signature.to_bytes()
    }
}

/// The fields an order signs. `terms` is what the position stores; makers get it from
/// [`crate::terms::Terms::open`] through [`crate::QuoteBuilder`].
#[derive(Debug, Clone)]
pub struct OrderPreimageArgs {
    pub program_id: [u8; 32],
    pub is_taker_buy: bool,
    pub terms: ChainTerms,
    pub market: [u8; 32],
    pub quantity: u64,
    pub gross_price: u64,
    pub valid_until: u64,
    pub maker: [u8; 32],
    pub taker: [u8; 32],
    pub nonce: u64,
}

#[derive(Debug, Error)]
pub enum OrderError {
    #[error("keypair public key does not match its secret key")]
    KeypairPublicKeyMismatch,
    #[error("invalid signing key: {0}")]
    InvalidSigningKey(String),
    #[error("invalid verifying key: {0}")]
    InvalidVerifyingKey(String),
    #[error("signature verification failed")]
    InvalidSignature,
    #[error(transparent)]
    Wire(#[from] WireError),
}

/// Solana's chain id in every order preimage.
pub const SOLANA_CHAIN_ID: u64 = 0;

/// Cash structures and collars append their legs and payer to the physical layout.
pub const STRUCTURE_ORDER_PREIMAGE_LEN: usize = ORDER_PREIMAGE_LEN + LEGS_BYTES + 1;

/// The physical layout for covered calls and cash-secured puts, the structure layout otherwise.
#[must_use]
pub fn build_order_preimage(args: &OrderPreimageArgs) -> Vec<u8> {
    let mut buf = Vec::with_capacity(STRUCTURE_ORDER_PREIMAGE_LEN);
    buf.extend_from_slice(&ORDER_DOMAIN_TAG);
    buf.extend_from_slice(&SOLANA_CHAIN_ID.to_le_bytes());
    buf.extend_from_slice(&args.program_id);
    buf.push(u8::from(args.is_taker_buy));
    buf.push(args.terms.position_type() as u8);
    buf.extend_from_slice(&args.market);
    for value in [
        args.terms.strike(),
        args.quantity,
        args.gross_price,
        args.valid_until,
    ] {
        buf.extend_from_slice(&value.to_le_bytes());
    }
    buf.extend_from_slice(&args.maker);
    buf.extend_from_slice(&args.taker);
    buf.extend_from_slice(&args.nonce.to_le_bytes());
    if args.terms.position_type().has_legs() {
        buf.extend_from_slice(args.terms.legs_bytes());
        buf.push(args.terms.payer() as u8);
    }
    buf
}

#[must_use]
pub fn compute_order_id(args: &OrderPreimageArgs) -> [u8; ORDER_ID_LEN] {
    Sha256::digest(build_order_preimage(args)).into()
}

pub fn order_id_hex(order_id: &[u8; ORDER_ID_LEN]) -> String {
    encode_hex(order_id)
}

pub fn order_preimage_hex(preimage: &[u8]) -> String {
    encode_hex(preimage)
}

/// Sign an order id from raw secret bytes.
///
/// Repeated signing should reuse a [`BytesSigner`] with [`sign_order_id_with_signer`]
/// to avoid expanding the key on each call.
pub fn sign_order_id_bytes(
    order_id: &[u8; ORDER_ID_LEN],
    signing_key_bytes: &[u8; 32],
) -> Result<[u8; 64], OrderError> {
    let signing_key = SigningKey::from_bytes(signing_key_bytes);
    let signature: Signature = signing_key.sign(order_id);
    Ok(signature.to_bytes())
}

/// Base58 form of [`sign_order_id_bytes`], and it re-expands the key the same way.
pub fn sign_order_id_base58(
    order_id: &[u8; ORDER_ID_LEN],
    signing_key_bytes: &[u8; 32],
) -> Result<String, OrderError> {
    let sig = sign_order_id_bytes(order_id, signing_key_bytes)?;
    Ok(encode_base58(&sig))
}

pub fn sign_order_id_with_signer<S: SignerLike + ?Sized>(
    order_id: &[u8; ORDER_ID_LEN],
    signer: &S,
) -> [u8; 64] {
    signer.sign_message(order_id)
}

pub fn sign_order_id_with_signer_base58<S: SignerLike>(
    order_id: &[u8; ORDER_ID_LEN],
    signer: &S,
) -> String {
    signer.sign_message_base58(order_id)
}

pub async fn sign_order_id_with_async_signer<S: AsyncSignerLike + ?Sized>(
    order_id: &[u8; ORDER_ID_LEN],
    signer: &S,
) -> Result<[u8; 64], SigningError> {
    sign_verified(signer, order_id).await
}

pub fn verify_order_id_signature_bytes(
    order_id: &[u8; ORDER_ID_LEN],
    signature: &[u8; 64],
    verifying_key_bytes: &[u8; 32],
) -> Result<(), OrderError> {
    let verifying_key = VerifyingKey::from_bytes(verifying_key_bytes)
        .map_err(|err| OrderError::InvalidVerifyingKey(err.to_string()))?;
    let signature = Signature::from_bytes(signature);
    verifying_key
        .verify(order_id, &signature)
        .map_err(|_| OrderError::InvalidSignature)
}

pub fn verify_order_id_signature_base58(
    order_id_hex: &str,
    signature_base58: &str,
    pubkey_base58: &str,
) -> Result<(), OrderError> {
    let order_id = decode_hex32(order_id_hex)?;
    let signature = decode_base58_64(signature_base58)?;
    let pubkey = decode_base58_32(pubkey_base58)?;
    verify_order_id_signature_bytes(&order_id, &signature, &pubkey)
}

pub fn sign_order_id_from_base58_keypair(
    order_id_hex: &str,
    keypair_base58: &str,
) -> Result<String, OrderError> {
    let order_id = decode_hex32(order_id_hex)?;
    let keypair = decode_base58_64(keypair_base58)?;
    let signer = BytesSigner::from_keypair(&keypair)?;
    Ok(sign_order_id_with_signer_base58(&order_id, &signer))
}

fn decode_hex32(hex_str: &str) -> Result<[u8; 32], OrderError> {
    crate::wire::decode_hex_32(hex_str).map_err(OrderError::Wire)
}
