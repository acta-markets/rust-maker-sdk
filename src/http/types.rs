use serde::{Deserialize, Serialize};
use serde_with::{DisplayFromStr, serde_as};
use std::time::SystemTime;

use crate::Address32;
use crate::types::unix_time::UnixSeconds;

pub use crate::types::VaultLeg;
use crate::ws::types::{MarketInfo, TokenInfo};

/// The capital instruction the vault's state requires next; deposit-window timing is the operator's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum NextCapitalStep {
    None,
    /// A staged swap must unstage before equity or cycle finalization.
    AwaitUnstage,
    ComputeEquity,
    ProcessDeposits {
        count: u32,
    },
    ProcessWithdrawals {
        count: u32,
    },
    FinalizeCycle,
    /// Closing to WithdrawOnly: governance at any time, anyone from `opens_at` (Unix seconds).
    FinalizeShutdown {
        opens_at: u64,
    },
    UnlockManagerStake,
    CloseVault,
}

/// Public `/api/v1/vaults` row. Amounts and times arrive as decimal strings and decode to numbers.
#[serde_as]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Vault {
    pub vault_pda: Address32,
    pub vault_id: String,
    pub governance: Address32,
    pub fee_recipient: Address32,
    pub primary_delegate: Address32,
    pub main_mint: Address32,
    pub second_mint: Address32,
    pub share_mint: Address32,
    pub main_token_program: TokenProgramKind,
    pub second_token_program: TokenProgramKind,
    pub main_decimals: u8,
    pub second_decimals: u8,
    /// `idle`, `active`, `settling` or `processing_capital`.
    pub phase: String,
    /// `normal`, `frozen`, `emergency_unwind`, `withdraw_only` or `closing`.
    pub safety: String,
    pub capabilities: u32,
    /// `null` while no cycle is open.
    #[serde_as(as = "Option<UnixSeconds>", no_default)]
    pub active_expiry_ts: Option<SystemTime>,
    pub open_positions: u64,
    #[serde_as(as = "DisplayFromStr")]
    pub total_shares: u64,
    #[serde_as(as = "DisplayFromStr")]
    pub share_price: u64,
    #[serde_as(as = "DisplayFromStr")]
    pub equity: u64,
    pub capital_generation: u64,
    pub second_leg_generation: u64,
    pub accepting_deposits: bool,
    pub equity_computed: bool,
    pub pending_deposit_count: u32,
    pub pending_withdraw_count: u32,
    #[serde_as(as = "DisplayFromStr")]
    pub pending_deposit_amount: u64,
    #[serde_as(as = "DisplayFromStr")]
    pub pending_withdraw_shares: u64,
    pub performance_fee_bps: u16,
    pub management_fee_bps: u16,
    pub manager_stake_min_bps: u16,
    #[serde_as(as = "DisplayFromStr")]
    pub share_price_hwm: u64,
    #[serde_as(as = "UnixSeconds")]
    pub last_hwm_update_at: SystemTime,
    /// `null` until governance first resets the high-water mark.
    #[serde_as(as = "Option<UnixSeconds>", no_default)]
    pub last_hwm_reset_at: Option<SystemTime>,
    #[serde_as(as = "UnixSeconds")]
    pub last_settlement_at: SystemTime,
    /// Deposit cap in main atoms; `0` = no cap.
    #[serde_as(as = "DisplayFromStr")]
    pub cap_limit: u64,
    pub capital_fallback_delay_seconds: u64,
    pub next_capital_step: NextCapitalStep,
    /// `null` until the operator first sets a deposit window.
    #[serde_as(as = "Option<UnixSeconds>", no_default)]
    pub deposit_window_set_at: Option<SystemTime>,
    /// `null` until the balance watcher observes the vault accounts.
    #[serde(deserialize_with = "crate::wire::deserialize_required_option")]
    pub balances: Option<VaultBalances>,
    /// `null` while nothing is staged.
    #[serde(deserialize_with = "crate::wire::deserialize_required_option")]
    pub staging: Option<VaultStaging>,
    /// The next stage carries `staged_generation + 1`.
    pub staged_generation: u64,
    pub projection: ProjectionCursor,
    /// `null` while the main mint has no USD price.
    #[serde(deserialize_with = "crate::wire::deserialize_required_option")]
    pub tvl_usd: Option<VaultTvl>,
    pub stats: VaultStatsState,
    #[serde(deserialize_with = "crate::wire::deserialize_required_option")]
    pub metadata: Option<VaultMetadata>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultMetadata {
    pub name: String,

    #[serde(deserialize_with = "crate::wire::deserialize_required_option")]
    pub curator: Option<String>,

    #[serde(deserialize_with = "crate::wire::deserialize_required_option")]
    pub strategy: Option<String>,

    #[serde(deserialize_with = "crate::wire::deserialize_required_option")]
    pub description: Option<String>,

    #[serde(deserialize_with = "crate::wire::deserialize_required_option")]
    pub website: Option<String>,
    /// X handle without `@`.

    #[serde(deserialize_with = "crate::wire::deserialize_required_option")]
    pub twitter: Option<String>,

    #[serde(deserialize_with = "crate::wire::deserialize_required_option")]
    pub logo_url: Option<String>,
    /// `null` when Earn does not feature the vault.
    #[serde(deserialize_with = "crate::wire::deserialize_required_option")]
    pub featured: Option<VaultFeatured>,
}

/// Earn features the vault; lower `rank` first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultFeatured {
    pub rank: u32,
    /// An APR assumption shown until the vault has its own returns; never a live result.
    #[serde(deserialize_with = "crate::wire::deserialize_required_option")]
    pub estimate: Option<AprEstimate>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AprEstimate {
    pub staking_apr_bps: u32,
    pub premium_apr_bps: u32,
}

/// Leg balance moved into a vault ATA of another mint, pending return to a leg.
#[serde_as]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultStaging {
    pub mint: Address32,
    pub from_leg: VaultLeg,
    #[serde_as(as = "DisplayFromStr")]
    pub amount: u64,
    #[serde_as(as = "UnixSeconds")]
    pub staged_at: SystemTime,
    /// The open slot's generation; an unstage names it.
    pub generation: u64,
}

/// Live SPL balances of the vault accounts, from the backend's balance watcher.
#[serde_as]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultBalances {
    #[serde_as(as = "DisplayFromStr")]
    pub main: u64,
    #[serde_as(as = "DisplayFromStr")]
    pub second: u64,
    #[serde_as(as = "DisplayFromStr")]
    pub live_share_supply: u64,
    #[serde_as(as = "DisplayFromStr")]
    pub manager_stake_shares: u64,
    #[serde_as(as = "UnixSeconds")]
    pub observed_at: SystemTime,
    pub slot: u64,
}

/// `equity` at the main mint's USD oracle price, 1e9 scale.
#[serde_as]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultTvl {
    #[serde_as(as = "DisplayFromStr")]
    pub value_1e9: u128,
    #[serde_as(as = "UnixSeconds")]
    pub price_published_at: SystemTime,
}

/// Indexed statistics; `behind` while they are for an older capital generation.
#[serde_as]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum VaultStatsState {
    NotIndexed {},
    Behind {
        #[serde_as(as = "UnixSeconds")]
        created_at: SystemTime,
    },
    Current {
        #[serde_as(as = "UnixSeconds")]
        created_at: SystemTime,
        #[serde_as(as = "UnixSeconds")]
        computed_at: SystemTime,
        /// `null` until the generation's first checkpoint is indexed.
        #[serde(deserialize_with = "crate::wire::deserialize_required_option")]
        generation: Option<VaultGeneration>,
    },
}

/// The current capital generation.
#[serde_as]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VaultGeneration {
    /// `null` when the generation has no checkpoint yet.
    #[serde_as(as = "Option<UnixSeconds>", no_default)]
    pub started_at: Option<SystemTime>,
    pub premium: Vec<VaultPremium>,
    pub fees: VaultFees,
    pub depositors: u64,
    pub performance: Box<VaultPerformance>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TokenProgramKind {
    #[serde(rename = "legacy_spl")]
    LegacySpl,
    #[serde(rename = "token_2022")]
    Token2022,
}

#[serde_as]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectionCursor {
    pub version: u64,
    pub slot: u64,
    pub transaction_index: u32,
    pub signature: String,
    pub event_index: u32,
}

/// Net premium per quote mint, in quote atoms, for the current cycle and generation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultPremium {
    pub quote_mint: Address32,
    pub cycle: PremiumFlow,
    pub generation: PremiumFlow,
}

#[serde_as]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PremiumFlow {
    #[serde_as(as = "DisplayFromStr")]
    pub received: u128,
    /// Protocol fee included.
    #[serde_as(as = "DisplayFromStr")]
    pub paid: u128,
}

/// Generation totals in main atoms.
#[serde_as]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultFees {
    #[serde_as(as = "DisplayFromStr")]
    pub management_fee_assessed: u128,
    #[serde_as(as = "DisplayFromStr")]
    pub performance_fee_assessed: u128,
    #[serde_as(as = "DisplayFromStr")]
    pub realized_fee_value: u128,
}

/// Metrics are `null` while the vault's history does not cover their window.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VaultPerformance {
    pub returns: VaultReturns,
    #[serde(deserialize_with = "crate::wire::deserialize_required_option")]
    pub apy_30d: Option<f64>,
    #[serde(deserialize_with = "crate::wire::deserialize_required_option")]
    pub apy_90d: Option<f64>,
    #[serde(deserialize_with = "crate::wire::deserialize_required_option")]
    pub max_drawdown_pct: Option<f64>,
    #[serde(deserialize_with = "crate::wire::deserialize_required_option")]
    pub worst_cycle_return_pct: Option<f64>,
    #[serde(deserialize_with = "crate::wire::deserialize_required_option")]
    pub losing_cycles: Option<u64>,
    pub cycles_completed: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VaultReturns {
    #[serde(
        rename = "7d",
        deserialize_with = "crate::wire::deserialize_required_option"
    )]
    pub d7: Option<WindowReturn>,
    #[serde(
        rename = "30d",
        deserialize_with = "crate::wire::deserialize_required_option"
    )]
    pub d30: Option<WindowReturn>,
    #[serde(
        rename = "90d",
        deserialize_with = "crate::wire::deserialize_required_option"
    )]
    pub d90: Option<WindowReturn>,
    #[serde(deserialize_with = "crate::wire::deserialize_required_option")]
    pub all: Option<WindowReturn>,
}

/// Net-of-fee booked share price return between two checkpoint times.
#[serde_as]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WindowReturn {
    pub return_pct: f64,
    #[serde_as(as = "UnixSeconds")]
    pub window_start_at: SystemTime,
    #[serde_as(as = "UnixSeconds")]
    pub window_end_at: SystemTime,
}

/// Public `/api/v1/vaults/{pda}/positions` row.
#[serde_as]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultPosition {
    pub vault_pda: Address32,
    pub position_pda: Address32,
    pub order_id: String,
    pub role: VaultPositionRole,
    pub market_pda: Address32,
    /// The vault's legs.
    pub terms: crate::terms::Terms,
    /// What the vault locked at open.
    pub collateral: crate::ws::types::Collateral,
    #[serde_as(as = "DisplayFromStr")]
    pub quantity: u64,
    /// Quote atoms the vault paid at open (protocol fee included) or, negative, received.
    pub premium_atoms: crate::SignedAtoms,
    pub counterparty_owner: Address32,
    /// Base units of the funding mint; `null` when the funding was not recorded.
    #[serde_as(as = "Option<DisplayFromStr>", no_default)]
    pub funded_amount: Option<u64>,
    pub status: VaultPositionStatus,
    pub close: PositionClose,
    #[serde_as(as = "UnixSeconds")]
    pub created_at: SystemTime,
    #[serde_as(as = "UnixSeconds")]
    pub acquired_at: SystemTime,
    /// `null` when the projection did not record the transaction.
    #[serde(deserialize_with = "crate::wire::deserialize_required_option")]
    pub transaction_signature: Option<String>,
}

#[serde_as]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PositionClose {
    Open {},
    /// An unfunded in-the-money option after the fixing: the writer is paid as if exercised,
    /// the holder receives nothing.
    Liquidated {
        #[serde_as(as = "UnixSeconds")]
        closed_at: SystemTime,
        settlement_price: crate::types::ids::Price,
        received: crate::ws::types::Received,
    },
    /// The fixing and what the vault received at settlement.
    Settled {
        #[serde_as(as = "UnixSeconds")]
        closed_at: SystemTime,
        settlement: crate::ws::types::PositionSettlement,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VaultPositionRole {
    Writer,
    Holder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VaultPositionStatus {
    Open,
    Funded,
    Liquidated,
    Settled,
}

/// Public `/api/v1/vaults/{pda}/exposure`: outstanding positions at the indicative spot.
#[serde_as]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VaultExposure {
    #[serde(deserialize_with = "crate::ws::types::deserialize_required_nullable")]
    pub next_cursor: Option<String>,
    pub vault_pda: Address32,
    /// Unix seconds the positions were read; never older than 15 s.
    #[serde_as(as = "UnixSeconds")]
    pub as_of: SystemTime,
    pub positions: Vec<VaultExposurePosition>,
    pub totals: Vec<VaultExposureTotal>,
}

/// `intrinsic` is in quote atoms: positive for holder legs, negative for writer legs.
#[serde_as]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VaultExposurePosition {
    pub position_pda: Address32,
    pub market_pda: Address32,
    /// The vault's legs.
    pub terms: crate::terms::Terms,
    pub role: VaultPositionRole,
    pub status: VaultPositionStatus,
    #[serde_as(as = "DisplayFromStr")]
    pub quantity: u64,
    #[serde_as(as = "UnixSeconds")]
    pub expiry_ts: SystemTime,
    pub underlying_mint: Address32,
    pub quote_mint: Address32,
    #[serde(deserialize_with = "crate::wire::deserialize_required_option")]
    pub decimals: Option<ExposureDecimals>,
    /// `null` while the oracle cache has no price.
    #[serde(deserialize_with = "crate::wire::deserialize_required_option")]
    pub spot: Option<ExposureSpot>,
    /// Physical positions against a priced spot; `null` for spreads.
    #[serde(deserialize_with = "crate::wire::deserialize_required_option")]
    pub moneyness: Option<Moneyness>,
    #[serde_as(as = "Option<DisplayFromStr>", no_default)]
    pub intrinsic: Option<i128>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExposureDecimals {
    pub underlying: u8,
    pub quote: u8,
}

/// Underlying price in quote, 1e9 scale, from the oracle cache.
#[serde_as]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExposureSpot {
    #[serde_as(as = "DisplayFromStr")]
    pub price: u64,
    #[serde_as(as = "UnixSeconds")]
    pub published_at: SystemTime,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Moneyness {
    pub distance_pct: f64,
    pub itm: bool,
}

/// `null` when any position of the quote mint lacks the value.
#[serde_as]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultExposureTotal {
    pub quote_mint: Address32,
    #[serde_as(as = "Option<DisplayFromStr>", no_default)]
    pub notional_at_strike: Option<u128>,
    #[serde_as(as = "Option<DisplayFromStr>", no_default)]
    pub outstanding_intrinsic: Option<i128>,
}

/// Public `/api/v1/vaults/{pda}/cycles` row.
#[serde_as]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VaultCycle {
    pub cycle_number: u64,
    /// `null` for cycles recorded before generations were tracked.
    #[serde(deserialize_with = "crate::wire::deserialize_required_option")]
    pub capital_generation: Option<u64>,
    #[serde_as(as = "UnixSeconds")]
    pub expiry_ts: SystemTime,
    #[serde_as(as = "UnixSeconds")]
    pub started_at: SystemTime,
    #[serde_as(as = "DisplayFromStr")]
    pub share_price_start: u64,
    #[serde_as(as = "DisplayFromStr")]
    pub equity_start: u64,
    pub state: CycleState,
    pub positions_opened: u32,
    pub positions_settled: u32,
    #[serde_as(as = "DisplayFromStr")]
    pub performance_fee_assessed: u128,
    #[serde_as(as = "DisplayFromStr")]
    pub management_fee_assessed: u128,
}

#[serde_as]
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CycleState {
    Running {},
    /// Equity is computed at the boundary; the cycle is not finalized yet.
    Priced {
        #[serde_as(as = "DisplayFromStr")]
        share_price_end: u64,
        #[serde_as(as = "DisplayFromStr")]
        equity_end: u64,
        #[serde(deserialize_with = "crate::wire::deserialize_required_option")]
        return_pct: Option<f64>,
    },
    Finished {
        #[serde_as(as = "UnixSeconds")]
        finished_at: SystemTime,
        #[serde_as(as = "DisplayFromStr")]
        share_price_end: u64,
        #[serde_as(as = "DisplayFromStr")]
        equity_end: u64,
        /// `null` when the start share price is zero.
        #[serde(deserialize_with = "crate::wire::deserialize_required_option")]
        return_pct: Option<f64>,
    },
}

/// Public `/api/v1/vaults/{pda}/deposit-requests` row.
#[serde_as]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultDepositRequest {
    pub wallet: Address32,
    #[serde_as(as = "DisplayFromStr")]
    pub amount: u64,
    #[serde_as(as = "UnixSeconds")]
    pub created_at: SystemTime,
    #[serde(deserialize_with = "crate::wire::deserialize_required_option")]
    pub transaction_signature: Option<String>,
}

/// Public `/api/v1/vaults/{pda}/withdraw-requests` row.
#[serde_as]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultWithdrawRequest {
    pub wallet: Address32,
    #[serde_as(as = "DisplayFromStr")]
    pub shares: u64,
    #[serde_as(as = "UnixSeconds")]
    pub created_at: SystemTime,
    #[serde(deserialize_with = "crate::wire::deserialize_required_option")]
    pub transaction_signature: Option<String>,
}

/// `/api/v1/vaults/{pda}/obligations` at one `projection_version`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultObligations {
    pub vault_pda: Address32,
    pub projection_version: u64,
    pub deposit_requests: RequestQueue<VaultDepositRequest>,
    pub withdraw_requests: RequestQueue<VaultWithdrawRequest>,
    pub unfunded_holdings: Vec<UnfundedHolding>,
    pub pending_updates: Vec<PendingVaultUpdate>,
}

/// The first page of a request queue; `total` is the on-chain queue length.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequestQueue<T> {
    pub total: u32,
    pub requests: Vec<T>,
    #[serde(deserialize_with = "crate::wire::deserialize_required_option")]
    pub next_cursor: Option<String>,
}

/// A physical option the vault bought and must fund before settlement.
#[serde_as]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnfundedHolding {
    pub position_pda: Address32,
    pub order_id: String,
    pub market_pda: Address32,
    pub position_type: HoldingType,
    #[serde_as(as = "DisplayFromStr")]
    pub strike: u64,
    #[serde_as(as = "DisplayFromStr")]
    pub quantity: u64,
    pub expiry_ts: u64,
    /// What `fund_holder_position` transfers from the vault.
    pub funding: HoldingFunding,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HoldingType {
    CoveredCall,
    CashSecuredPut,
}

#[serde_as]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HoldingFunding {
    pub mint: Address32,
    #[serde_as(as = "DisplayFromStr")]
    pub amount: u64,
}

/// A governance update queued on chain, applicable from `activates_at`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingVaultUpdate {
    pub kind: VaultUpdateKind,
    pub activates_at: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VaultUpdateKind {
    CapLimit,
    Fees,
    HwmReset,
    Capabilities,
    GovernanceAuthority,
    SecondLeg,
}

/// Public `/api/v1/vaults/{pda}/swaps` row: a swap the vault executed, served or self-built.
#[serde_as]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultSwapRecord {
    pub id: String,
    pub kind: VaultSwapRecordKind,
    /// The vault's second mint when the swap executed.
    pub second_mint: Address32,
    pub actor: Address32,
    #[serde_as(as = "DisplayFromStr")]
    pub amount_in: u64,
    #[serde_as(as = "DisplayFromStr")]
    pub amount_out: u64,
    #[serde_as(as = "UnixSeconds")]
    pub created_at: SystemTime,
    pub transaction_signature: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum VaultSwapRecordKind {
    Rebalance {
        direction: crate::types::VaultSwapDirection,
    },
    Recovery {
        direction: crate::types::VaultSwapDirection,
    },
    EmergencyConvert {
        direction: crate::types::VaultSwapDirection,
    },
    ClosingConvert {
        direction: crate::types::VaultSwapDirection,
    },
    Stage(VaultSwapStaging),
    Unstage(VaultSwapStaging),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultSwapStaging {
    pub leg: crate::types::VaultLeg,
    pub mint: Address32,
    pub generation: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct VaultSwapsResponse {
    pub(super) swaps: Vec<VaultSwapRecord>,
    #[serde(deserialize_with = "crate::wire::deserialize_required_option")]
    pub(super) next_cursor: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct VaultCyclesResponse {
    pub(super) cycles: Vec<VaultCycle>,
    #[serde(deserialize_with = "crate::wire::deserialize_required_option")]
    pub(super) next_cursor: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct VaultRequestsResponse<T> {
    pub(super) requests: Vec<T>,
    #[serde(deserialize_with = "crate::wire::deserialize_required_option")]
    pub(super) next_cursor: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct VaultPositionsResponse {
    pub(super) positions: Vec<VaultPosition>,
    pub(super) next_cursor: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct VaultsResponse {
    #[serde(deserialize_with = "crate::wire::deserialize_required_option")]
    pub next_cursor: Option<String>,
    pub(super) vaults: Vec<Vault>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct MarketsResponse {
    #[serde(deserialize_with = "crate::wire::deserialize_required_option")]
    pub next_cursor: Option<String>,
    pub(super) markets: Vec<MarketInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct TokensResponse {
    #[serde(deserialize_with = "crate::wire::deserialize_required_option")]
    pub next_cursor: Option<String>,
    pub(super) tokens: Vec<TokenInfo>,
}

/// Public `/api/v1/venue`: limits the server validates against.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Venue {
    pub program_id: crate::Address32,
    pub min_quote_validity_seconds: u32,
    pub settlement_buffer_seconds: u32,
    pub quote_refresh_lead_seconds: u32,
    pub min_rfq_timeout_seconds: u32,
    pub max_rfq_timeout_seconds: u32,
    pub signature_timeout_seconds: u64,
    /// `0` = unlimited.
    pub max_quotes_per_rfq: u64,
    /// `0` = unlimited.
    pub max_active_rfqs_per_taker: u64,
    pub pre_expiry_cutoff_seconds: u64,
    /// Largest `limit` any paged request accepts.
    pub max_page_size: u32,
    /// Most quotes one `BatchQuotes` message may carry.
    pub max_batch_quotes: u32,
}
