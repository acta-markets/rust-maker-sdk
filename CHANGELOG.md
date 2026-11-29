# Changelog

## 0.14.0 - 2026-11-29

Breaking: new required wire fields.

- `TokenInfo.display` is `Unset` or `Described { name, logo_url, asset_class, rank }`.
- `VaultMetadata.listing` is `Unlisted` or `Featured { rank, estimate }`.
- `GetMarketDescriptorsMessage.market_pda` is `QueryFilter::All {}` or `QueryFilter::Only { value }`
  for one market's descriptor.

## 0.13.1 - 2026-11-25

Breaking: one stream per quote, RFQ and taker order, one reply per command; every order ends once.

- `QuoteUpdate { rfq_id, order_id, state }` replaces the eight `Quote*` events and `QuoteCancelled`.
  Every state but `live` and `selected` is terminal; `refresh_requested` means quote again with a
  fresh order. Book states carry `rfq_version`: drop only a lower one, several frames can share
  a version (same for `order_version`).
- A replaced quote ends with `cancelled` (`replaced`) before the new one's `live`; `live` has no
  `replaced` and `ReplacedQuote` is gone. `QuoteCancelReason::RfqAccepted` is gone.
- `filled` has no `expiry_ts`; read it from the market.
- `rejected` refuses one submission: `QuoteOutcomeTracker` ignores it for an order already
  `live` or `selected`. Reusing a known order id is `rejected` with `duplicate_order_id`.
- `CancelRfq` gets one `Reply`: `send_await` correlates it and `VaultOperatorClient::cancel_rfq`
  returns it as `VaultRequestError`. `QuoteRejectedMessage` is gone.
- `RfqUpdate { rfq_id, rfq_version, state }` replaces `RfqLocked`, `RfqAvailableAgain` and
  `RfqClosed`; `YourQuote` is gone.
- `OrderUpdate { order_id, order_version, state }` replaces `OrderAccepted`, `OrderSubmitted`,
  `OrderConfirmed` and `OrderFailed`.
- `Reply { request_id, result }` answers every command: it replaces `CommandAccepted`, the cancel
  acks, `RequestError`, the subscribe acks and the swap results. `BatchQuotesAck` is gone, each
  batched quote gets its own `QuoteUpdate`.
- `VaultOperatorClient::swap_quote` returns `SwapQuote`, `swap_submit_in_epoch` the `execution_id`.
- New reject reasons `rfq_locked`, `quote_locked`, `replaced_order_not_found`,
  `invalid_valid_until`, `overloaded`; `ServerError::RateLimited { retry_after_ms }`;
  `taker_buy_unsupported` is gone.
- Vaults buy from makers: `VaultDelegatePermissions::BUY_FROM_MAKERS` and `VaultManager` builders
  for opcodes 82-85. `sell_rfq` is `trade_rfq` with a `side`, the `Sale*` types are `Trade*`,
  `VaultSaleTerms` is `VaultOpenTerms`.
- `trade_rfq` ends as soon as the accepted order fails or the RFQ reopens or closes:
  `TradeError::OrderFailed`, `Released` and `Closed` carry the server's reason.
- HTTP: `Vault.next_capital_step`, `HttpClient::vault_position`, `vault_obligations` and
  `vault_swaps`.
- `QuoteOutcome::Released` and `QuoteOutcome::RefreshRequested` (with `min_valid_until`);
  `QuoteLossReason::RfqAccepted` is gone.
- A vault grant change closes the session with `CloseCode::VaultSessionInvalidated` (4007).
- `OrderExecutionState::Expired`: past `valid_until` with no position, so never traded.

## 0.12.0 - 2026-11-16

Breaking: vault code moved behind the `vault` feature.

- `chain::vault` (`VaultManager`, served-transaction verification, curator routing) and
  `ChainError::Vault` need `vault`; `chain` and `chain-rpc` alone are the maker surface.
- `build_settle_position_ix`, `settle_position_sequence` and the matching `ChainClient` methods
  move from `chain::vault` to `chain`, so a maker settles without `vault`.
- `solana-sdk` is replaced by its component crates (`solana-pubkey`, `solana-instruction`,
  `solana-message`, `solana-transaction`, `solana-keypair`, `solana-signature`, `solana-signer`,
  `solana-hash`, `solana-account`, `solana-sdk-ids`). The types are the same ones `solana-sdk`
  re-exports. `chain` drops from 205 to 106 crates, `vault` from 233 to 137.
- `base64` is a `vault` dependency only.
- `chain` without `chain-rpc` compiles again.

## 0.11.1 - 2026-11-16

- `ChainClient::withdraw_position_funds` / `build_withdraw_position_funds_ixs` with
  `WithdrawPositionFundsArgs`, `PositionSnapshot::withdraw_instructions` and
  `chain::build_withdraw_position_funds_ixs` take a Funded position's deposit back before expiry
  (`WithdrawFundsFromPosition`, opcode 81, the `DepositFundsToPosition` accounts); the position is
  Open again. A non-Funded position is refused with `ChainError::InvalidAccountData`, as the
  deposit refuses a non-Open one; native SOL stays wrapped.

## 0.11.0 - 2026-11-15

Breaking: one number encoding on WS and HTTP. The protocol string stays `1.0.0`, so an older
client passes `Hello` and then fails to decode amounts.

- Token amounts in atoms and the quote `nonce` are JSON decimal strings: `Price`, `Strike`,
  `Quantity`, `Balance`, `Volume` and `Nonce` serialize as `"123"` and decode only from a string
  of ASCII digits. WS fields that were numbers (prices, strikes, quantities, caps, balances,
  settlement payoffs, size rules) are now strings, as HTTP amounts already were.
- Timestamps, slots, counts, generations and durations are JSON numbers. HTTP fields that were
  strings are now numbers: vault `active_expiry_ts`, `open_positions`, `capital_generation`,
  `second_leg_generation`, `staged_generation`, `last_hwm_update_at`, `last_hwm_reset_at`,
  `last_settlement_at`, `capital_fallback_delay_seconds`, staging `staged_at`/`generation`,
  deposit window `set_at`, balances `observed_at`/`slot`, TVL `price_published_at`, stats
  `created_at`/`computed_at`, `started.at`, return windows, `projection.version`/`slot`; positions
  `created_at`/`acquired_at`/`closed_at`; exposure `as_of`, `expiry_ts`, spot `published_at`;
  cycles `cycle_number`, `generation`, `expiry_ts`, `started_at`, `finished_at`; deposit and
  withdraw requests `created_at`.
- `UnixSecondsString` is removed; HTTP time fields use `UnixSeconds`.

## 0.10.0 - 2026-11-12

Breaking: address and time fields are renamed after what they hold. The protocol string stays
`1.0.0`, so an older client passes `Hello` and then fails on the renamed fields. The program and
the order ID preimage are unchanged; signatures stay valid.

| Was | Now | Where |
|---|---|---|
| `market` (address or filter) | `market_pda` | `RfqRequest`, `PositionInfo`, `TradeInfo`, `ActiveRfqInfo`, `MyActiveRfqInfo`, `MakerQuoteInfo`, indicative prices, `GetPositions`, `GetMakerPositions`, `GetMyTrades`, `CancelAllQuotes`, `PositionOpened`, `MarketCreated`, `MarketFinalized` |
| `market` (descriptor object) | `market_descriptor` | `RfqBroadcast`, `IndicativePricesRequest`, `MarketDescriptorInfo` |
| `market_id` | `market_pda` | `RfqSkipped`, `CheckQuote`, `MarketCapInfo`, cap error `market_oi_cap_exceeded` |
| `maker` (owner wallet) | `maker_owner` | `QuoteReceived`, `QuotesUpdate`, `AcceptQuote`, `RfqClosed.winner` |
| `maker` (maker PDA) | `maker_pda` | `TradeInfo`, `PositionOpened` |
| `owner` | `maker_owner` | `MakerRegistered` |
| `owner` | `maker_owner` | HTTP `/makers` |
| `taker` | `taker_owner` | `TradeInfo`, `MakerTradeInfo`, `RfqBroadcast`, `ActiveRfqInfo`, `QuoteFilled`, `QuoteSelected`, `PositionOpened` |
| `tx_signature` | `transaction_signature` | `TradeInfo`, `MakerTradeInfo`, `QuoteFilled`, `OrderSubmitted` |
| `vault` | `vault_pda` | HTTP vault positions, depositors and depositor events |
| `counterparty` | `counterparty_owner` | HTTP vault positions |
| `active_expiry` | `active_expiry_ts` | HTTP vault |
| `position` | `position_pda` | `PositionSettled`, `PositionLiquidated`, HTTP vault positions and exposure |
| `underlying`, `quote` | `underlying_mint`, `quote_mint` | `MarketInfo` (WS and `GET /markets`) |
| `old_order_id` | `replaced_order_id` | `ReplaceQuote` |
| `sent_at_unix_ms` | `sent_at_ms` | `RfqBroadcast` |
| `server_time_unix_ms` | `server_now_at_ms` | `Welcome`, `Pong` |
| `signature_deadline` | `signature_deadline_at` | `QuoteSelected`, `SponsoredTxToSign` |
| `expiry` | `expiry_ts` | HTTP vault cycles and exposure |
| `event_time` | `occurred_at` | HTTP depositor events and vault cycles |
| `from_time`, `to_time` | `window_start_at`, `window_end_at` | HTTP vault performance windows |
| `spot_time`, `price_time` | `spot_published_at`, `price_published_at` | HTTP vault exposure, vault |
| `deposit_window_set_ts`, `last_hwm_reset_ts`, `last_hwm_update_ts`, `last_settlement_ts` | `*_at` | HTTP vault |
| `capital_fallback_delay_secs` | `capital_fallback_delay_seconds` | HTTP vault |
| query `underlying`, `quote`, `expiry` | `underlying_mint`, `quote_mint`, `expiry_ts` | `GET /markets`; the old names return 400 instead of an unfiltered list |

- `RfqAlreadyLocked` is `reconcile`: another of your orders holds the RFQ, and `MyActiveRfqs` shows it in `lock`. `RfqNotFound` and `RfqNotActive` are `refresh`. All three were `stop`.
- `TokenInfo.protocol_fees` is `quote { … }`, `not_quote_token` or `unavailable` (was `none` for both). `unavailable` is not a zero fee.
- `TokenMarketsInfo.session`: `continuous`, `open { closes_at }`, `closed { opens_at }`, `closed_indefinitely` (no session in two weeks) or `unknown` (no schedule published or loaded), from the underlying's price-feed schedule.
- A settled physical position's `settlement` says what each side received: `holder` and `writer`, each `{ collateral_atoms, settlement_atoms }`. Out of the money the holder gets its settlement deposit back only if it made one.
- `SwapQuoteResult.valid_until` is a number of Unix seconds, like every other `valid_until`.
- HTTP vault routes no longer use `null` for absent facts; each group is a tagged union: `balances` (`observed` or `unobserved`), `deposit_window`, `staging` (`none` or `staged`), `tvl_usd` (`priced` or `unpriced`), `stats` (`not_indexed`, `behind` or `current` with its `generation`), `metadata` (`none` or `set`); derived amounts are `{ "type": "available", "atoms" }` or `unavailable`, windowed metrics `available` or `insufficient_history`. Positions carry `funded_amount`, `close` (`open` or `closed { closed_at, is_otm }`) and `transaction`; exposure rows `decimals`, `spot`, `moneyness`, `intrinsic`; cycles `capital_generation` and `state` (`running`, `priced`, `finished`); depositors `deposit_request`, `withdraw_request` (`none` or `pending`), `totals` (`none` or `recorded`) and `boundary_price`. `product` is tagged by `type`, not `kind`. `null` remains only in `next_cursor` and the operator's free-text metadata.
- `QuoteLocked { rfq_locked }`, `QuoteNotFound` and `UnknownOrder` are `refresh` (were `stop`): they are races with state that moved on.
- `Welcome.rate_limits` no longer has `quotes`: quote messages need maker or Vault authentication, after which the shared `liquidity_provider` bucket is the only limit.
- `TokenInfo.session` (was the raw schedule) is now whether the feed trades now, the same union as `TokenMarketsInfo.session`: `continuous`, `open { closes_at }`, `closed { opens_at }`, `closed_indefinitely` or `unknown`. The schedule moved to `TokenInfo.schedule`: `unknown`, `continuous` or `pyth { spec }` (was `pyth_schedule { schedule }`). The token list is rebuilt at each session change.
- Rust field names equal the wire names; `http::MarketFilter` sends the new query parameters.
- HTTP types are typed: addresses are `Address32`, times `SystemTime`, amounts `u64`, `u128` or `i128` (decimal strings on the wire). `FleetListing::Listed` holds `Address32`.
- `VaultTxError::InvalidDeadline` is gone: no deadline arrives as a string.
- `Welcome.rate_limits` is required; the fallback to built-in defaults for older servers is gone.
- The managed client sends `CancelAllQuotes` and reconnects on a frame it cannot read on `/maker` and `/vault` (it kept the session and the quotes before). `ManagedWsEvent::UnreadableFrame` still fires first.
- Vault request lists page with `limit=200`, the route maximum (was 100).
- `http::Venue::max_batch_quotes`: the most quotes one `BatchQuotes` message may carry.
- Example `indicative` subscribes to `Rfqs` and `TakerBuyRfqs`; without a subscription the
  server sends no `IndicativePricesRequest`.
- Example `maker_state`: custody balances from `MyCaps`, reconciling in-flight fills with
  `GetOrderStatus` after a reconnect, and reading `PositionSettlement` of settled positions.

## 0.9.0 - 2026-11-11

Breaking: the wire no longer uses `null` for absent facts; they are tagged unions. The protocol
string stays `1.0.0`, so 0.8.x connects and then fails to decode the changed messages. Needs the
matching server.

- `AuthSuccess.role`: `{ type: "taker" }` or `{ type: "maker", maker_pda }` (was nullable `maker_pda`).
- Indicatives: `freshness` is `no_data`, `fresh { updated_at }` or `stale { updated_at }` (was `updated_at: 0` and `is_stale`); each strike has `price: { type: "none" } | { type: "quoted", price }` (was nullable `best_price`).
- `ActiveRfqInfo.best_price`, `MyActiveRfqInfo.best_price`, `QuoteBestStatus.current_best_price` and `QuoteOutbid.current_best_price` are `QuotedPrice`; `MyActiveRfqInfo.lock` is `unlocked` or `locked { order_id }` (was `locked_order_id`).
- `RfqClosed.winner` is `none` or `winner { maker, price, transaction }` with `transaction` `pending` or `sent { signature }`; `your_quote` is `none` or `quoted { order_id, status, price }`.
- `QuoteAcknowledged.replaced` is `none` or `replaced { order_id }` (was `replaced_order_id`).
- `MarketInfo.settlement` is `pending` or `fixed { price }` (was nullable `settlement_price`); `GlobalStats.usd` is `unavailable` or `available { … }`.
- `MakerTradeInfo.position` is `pending` or `confirmed { position_pda }`.
- `SwapQuoteResult.staging` is `"none"`, `"stage"` or `"unstage"`; `RequestError.delivery` gains `not_applicable` instead of `null`.
- Always set now: `RfqCreated.request_id` (equals `rfq_id`), `QuoteFilled.expiry_ts`, `QuoteReceived.net_price` (equals `price` without a fee configuration).
- `PositionInfo` carries `underlying_symbol` and `quote_symbol`; `MakerPositionInfo` is gone, maker reads return `PositionInfo`.
- `null` remains only for `next_cursor` on the last page.
- Rust: new types `QuotedPrice`, `IndicativeFreshness`, `AuthRole`, `RfqWinner`, `WinnerTransaction`,
  `YourQuote`, `ReplacedQuote`, `RfqLock`, `TradePosition`, `Settlement`, `UsdStats`, `SwapStaging`
  (`step()` maps it back to `VaultStagingStep`). `UsdTradeStats` is removed.

## 0.8.4 - 2026-11-10

Additive.

- `WelcomeData::rate_limits: Option<WsRateLimits>`: the connection's message budgets, `None` from an
  older server (`connection`, `wallet`,
  `rfqs`, `quotes`, `queries` as `RateLimit::{Unlimited, Bucket}`, and `liquidity_provider` as
  `ProviderRateLimit::{NotApplicable, Shared}`). The SDK does not delay frames by them; a bot that
  bursts can pace itself from `Welcome`.

## 0.8.3 - 2026-11-10

Additive.

- `ws::types::ErrorAction` and `ServerError::action()` / `WsErrorCode::action()`: what to do
  after an error (`retry`, `reauthenticate`, `refresh`, `reconcile`, `fix_request`, `stop`),
  matching the server's error catalog. `ErrorAction::for_delivery` turns any action into
  `reconcile` when `delivery` is `unknown`.

## 0.8.2 - 2026-11-09

Breaking: `Venue` drops `protocol_fee_bps_premium` and `protocol_fee_bps_volume`; fees are per
quote token now (`TokenInfo::protocol_fees`), so 0.8.1's `venue()` fails against this server.
Everything else is additive.

- `chain::build_maker_withdraw_native_sol_ixs` unwraps exactly the withdrawn amount through a
  temporary wSOL account (`chain::unwrap_account`); other wSOL in the owner's account stays
  wrapped. 0.8.1 closed the owner's wSOL account and unwrapped all of it.
- `paging::MAX_PAGE_SIZE` (200) is the largest `limit` any paged request accepts; the SDK's own
  requests use it. `/venue` reports it as `Venue::max_page_size`.
- `TokenInfo::protocol_fees: TokenProtocolFees`: `Quote { premium_bps, volume_bps }` from the
  token's on-chain config, or `None {}` for a token that quotes no market.
- `TokenInfo::session: TradingSession`: `Continuous {}` or `PythSchedule { schedule }` with the
  Pyth trading-hours string of the token's feed.

## 0.8.1 - 2026-11-09

- `WS_PROTOCOL_VERSION` is `1.0.0` again; the server stays on `1.0.0`. 0.8.0 sent `1.1.0` and is
  refused at Hello. The wire shapes are those of 0.8.0.

## 0.8.0 - 2026-11-09

WS protocol `1.1.0` (`WS_PROTOCOL_VERSION`); a `1.0.0` client is refused at Hello with `unsupported_protocol_version`.

- Indicatives are per taker side: `IndicativePricesRequestMessage`, `IndicativePricesResponseMessage`,
  `GetIndicativePricesMessage`, `IndicativePricesMessage` and `TokenMarketIndicatives` carry a
  required `side`. Echo the request's `side` in the response; the server no longer parses a
  response without it. Buy requests arrive only with a `TakerBuyRfqs` subscription.
- `PositionInfo.underlying_price: UnderlyingPrice` (`Available { price, published_at }` or
  `Unavailable {}`): the trusted oracle price the server prices RFQs with. `MakerPositionInfo`
  (`MakerPositions`, `MmSummary`) carries it too.
- `ServerMessage::RfqLocked(RfqLockedMessage { rfq_id, rfq_version, locked_at })`: another
  maker's quote was accepted; yours stays as a backup until `RfqAvailableAgain` or `RfqClosed`.
- `RfqCloseReason::ServerShutdown`: a graceful server stop closed the RFQ before its order
  reached the keeper; your quote reports `cancelled`.
- `QuoteReceived.net_price` on a buy is the gross price the buyer pays; it was shown net of the
  fee.
- `GetIndicativePrices` and `GetTokenMarketsInfo` failures arrive as `RequestError` with the
  request's `request_id`; `GetTokenMarketsInfo` for an underlying without active markets returns
  `market_not_found` instead of no response.

- `ServerError::is_quote_race` marks the normal quoting races (`RfqNotFound`, `RfqNotActive`,
  `RfqAlreadyLocked`, `QuoteLocked`, `QuoteNotFound`, `QuoteExpired`). The managed session logs
  them at debug; other `RequestError`s stay at error.
- `chain::build_maker_deposit_native_sol_ixs` wraps native SOL and deposits it into the Maker
  PDA custody; `chain::build_maker_withdraw_native_sol_ixs` withdraws wSOL and unwraps it by
  closing the owner's wSOL account (all wSOL held there returns as SOL).
- `io_observer`: `install` a process-wide `fn(Event)` to count HTTP requests, statuses and body
  bytes, WebSocket frames per stream and RPC methods. Nothing is recorded until one is installed.
- HTTP reuses one client per process; RPC clients share one connection pool per URL. HTTP and
  RPC accept gzip, deflate and brotli responses.

## 0.7.3 - 2026-11-05

- Breaking: `RfqCloseReason::LadderTimeout` is removed; the server never sends
  `ladder_timeout`, and an `RfqClosed` carrying it now fails to decode like any unknown reason.

## 0.7.2 - 2026-11-04

Requires the vault-writer program upgrade.

- Vaults write what wallets buy. `VaultManager::open_position_for_wallet_holder` and
  `open_spread_for_wallet_holder` build `OpenPositionForVaultWriter` /
  `OpenSpreadForVaultWriter` with holder byte 1 (the wallet signs slot 1, repeats in slot 7 and
  pays from its quote account). `VaultOpenIntent::Buy` lets the buying wallet verify the served
  transaction; the vault operator client refuses to sign it.
- Breaking renames by position role, opcodes unchanged: `open_position_as_writer`,
  `open_spread_as_writer` (holder byte 0), `open_position_as_holder`, `open_spread_as_holder`,
  `fund_holder_position`; delegate bits `OPEN_AS_WRITER`, `SIGN_HOLDER_QUOTES`, `FUND_HOLDER`
  and new `SIGN_WRITER_QUOTES` (`1 << 6`, `KNOWN_MASK` 0x7f). `can_write_buys` on the
  permissions and the vault client.
- Events version 2: `chain::events::decode_position_event` reads `PositionOpened` (every open:
  writer, holder, flags, side, terms, gross and net premium, collateral) and `SettleSpread`
  (kind 79); it replaces `decode_spread_event`. Version 1 envelopes are rejected.
- `build_settle_position_ix` / `settle_position_sequence` settle buys from the writer side: a
  maker wallet that wrote it or anyone for a vault writer. An unfunded buy returns collateral
  to the writer.
- The vault operator example quotes both sides.

## 0.7.1 - 2026-11-03

- `RfqCloseReason::NoEligibleMakers` (`no_eligible_makers`): no maker could receive the RFQ,
  so the server closes it at once instead of at its TTL. Only the taker receives it; a 0.7.0
  taker reads it as an unreadable frame.

## 0.7.0 - 2026-11-03

- Breaking rename, wire unchanged: `deposit_premium`/`withdraw_premium` are `maker_deposit`/
  `maker_withdraw`, with `MakerDepositArgs`, `MakerWithdrawArgs`, `build_maker_deposit_ixs` and
  `build_maker_withdraw_ixs`. Instruction bytes and account order are identical.
- Makers quote taker buys of physical options and spreads: subscribe to
  `WsChannel::TakerBuyRfqs`. Writing a buy moves collateral from Maker PDA custody.
  Vault RFQs stay sell only.
- `OpenSpread` carries a side byte (83 bytes). `decode_spread_event` reads the new
  `OpenTakerBuySpread` event and `OpenSpreadEvent::side` tells it apart.
- `PositionInfo::side` reads the `TAKER_BUY` flag. On a buy the wallet buyer is the
  `holder` and the maker the `writer`.
- Breaking rename, bytes unchanged: `PositionInfo` `taker_owner`/`maker_owner` are
  `writer`/`holder`; `FundPositionIxArgs`/`FundPositionArgs` take `holder`;
  `CashSettleDestinations { writer, holder }`; spread splits and `SettleSpreadEvent` carry
  `holder_payoff`/`writer_return`, and the event `writer`/`holder`. WS
  cash settlement fields are `holder_payoff` and `writer_return`.
- `PositionSettlement::NotExercised` reports an unfunded ITM buy.
- `PositionState::TerminalPending { slot, outcome }`: the chain has settled or liquidated the
  position but the server has not sealed that slot. It replaces the brief `unrenderable` entry
  a settling position used to show; caps and balances still follow the sealed state.

## 0.6.3

- A server frame this SDK cannot decode no longer drops the session. A pending request
  for it fails with `SendAwaitError::UnreadableResponse`, `ManagedWsEvent::UnreadableFrame`
  reports it, and message receivers get `ManagedReceiveError::Gap`, so state is rebuilt
  the same way as after any gap. Frames before `Ready` still fail the attempt.
- `ManagedWsEvent::Error` carries `ManagedWsFailure { kind, detail }` instead of a string.
- `HttpClient::vault_cycles`, `vault_deposit_requests` and `vault_withdraw_requests`.

## 0.6.2

- `MakerDataClient::request` is now `request_all`, because a list request follows every
  page. Use `request_page` when you may stop early.
- Readiness errors name the step that failed or timed out: subscription snapshot,
  subscription recovery or reconciliation reads.

## 0.6.1

Requires a server with paged lists. The WS protocol version stays `1.0.0`, so an
older SDK passes Hello and then fails on the changed list requests.

### Changed

- Every WS list takes a required `limit` (at most 200) and a tagged cursor, and returns
  a required nullable `next_cursor`. Timestamp cursors, the nested quote scopes and the
  dual MM cursors are gone.
- `MakerDataClient::request` and the `HttpClient` catalog methods now collect all pages
  through `paging::fetch_all`, so existing calls keep returning full lists.
- REST lists take an optional `limit` (default 50, at most 200, 100 for vault requests)
  and an optional opaque `cursor`.

### Added

- `MakerDataClient::request_page` for loading one page at a time.
- `paging::fetch_all`, a shared helper that follows `next_cursor`.

## 0.6.0

Breaking release for WS protocol `1.0.0`. Spreads and cash puts are part of the
base protocol, and the wire is closed: every field is present on every frame,
absent facts are `null`, and state-dependent shapes are tagged unions. Decoding
rejects unknown message types, error codes, enum values and missing fields.

### Breaking: types and identities

- Account, mint and PDA fields are `Address32` instead of base58 `String` across
  WS messages. `HttpClient::tokens` is keyed by `Address32`; `WsClient::start_auth`,
  `VaultOperatorConfig::{vault_pda, operator_pubkey}` and
  `VaultOperatorClient::vault_pda` use it too. Market filters on cancel and query
  messages are `QueryFilter<Address32>` instead of `Option<String>`.
- Address arguments are `Address32` too: `QuoteBuilder::maker_owner`,
  `VaultOperatorClient::operator_pubkey`, `HttpClient::{vault, vault_positions,
  vault_exposure, delegated_vaults}` and `MarketFilter::{underlying, quote}`.
  `HttpError::Address` and `VaultOperatorClient::vault_owner` (same as `vault_pda`)
  are removed.
- Wire types are exhaustive. `#[non_exhaustive]`, every `#[serde(other)]` arm and
  `ServerMessage::Unknown`, `ServerError::Unknown`, `WsErrorCode::Unknown` and
  `CapError::Unknown` are removed.

### Breaking: session and subscriptions

- Hello requires `on_disconnect`, `client_name` and `client_version`. Feature
  negotiation is removed, with `FEATURE_CANCEL_ON_DISCONNECT`, `FEATURE_QUOTE_EXPIRED`
  and `ManagedWsConfig::with_cancel_on_disconnect`; set `HelloData.on_disconnect`.
- A different protocol version gets `unsupported_protocol_version` and close 4006.
- Subscribe requires a nonempty `products: ProductSet` and always carries
  `underlying_mints` and `quote_mints` (`[]` means every mint). Each Subscribe
  replaces products and mints; channels add up. `AddMints` and `RemoveMints` take
  required lists. `SubscriptionUpdated` and `Subscriptions` always carry both lists.

### Breaking: products and orders

- RFQs, quotes, positions and trades carry required `terms: OptionTerms` and `side`.
  The `position_type`, `strike` and `upper_strike` wire fields are removed.
- `OptionTerms` has `covered_call`, `cash_secured_put`, `call_spread`, `put_spread`
  and `cash_put`. A cash put `{ strike: K }` signs as PutSpread legs (0, K).
- `PositionType` has no numeric tags; use `OptionTerms::to_chain()` and `from_chain()`.
- `TakerSide::Buy` is committed in the preimage but rejected with
  `taker_buy_unsupported`.
- `RfqBinding::offered_strikes` is replaced by `offered_terms`, and
  `QuoteBuilder::strike` by `terms`. `RfqCreated.order_options` lists `OptionTerms`.
- Spread orders use the 190-byte layout under the `ACTA` domain.
  `build_order_preimage` and `compute_order_id` return `Result` and reject spreads
  with `OrderError::SpreadLayoutRequired`.
- `spreads::STRIKE_TICK`, `MAX_WIDTH` and `SpreadError::StrikePolicy` are removed.
  The server enforces the per-mint strike tick.
- OpenSpread takes 16 accounts. `SettleSpreadEvent` gains `taker`. One owner on
  both sides may settle into one quote account.

### Breaking: positions and queries

- Position rows carry a required `state` (`open`, `funded`, `liquidated`,
  `settled { settlement: physical | cash }`), market decimals, `total_premium` and
  `revision { slot, transaction_index, instruction_index }`.
  `PositionReconciliationStatus` is removed.
- `PositionUpdated` is `{ position, update_type }` with the full row, coalesced by
  revision and sent to maker, maker-data, taker and vault sessions. `caps_snapshot`
  is removed from it.
- `total_premium` is `Balance`: net premium in quote atoms after the protocol fee.
- Queries take `QueryFilter::{All, Only}`, `TimeBound::{Unbounded, Bounded}` and
  `status: Vec<PositionStatus>` (`[]` means every status; `none` is removed).
- Pages take a required `limit`, rejected outside the endpoint range with
  `invalid_limit`, and `PageCursor::{Start, After { at, id }}`.
- `GetMyQuotes.scope` is `MakerQuoteScope::{Live, History { limit, cursor }}`.
  `include_stats` is removed.
- Error codes `invalid_cursor`, `invalid_position_status` and `invalid_query_scope`
  are removed. `invalid_limit`, `invalid_timeout` and the `spread_*` codes are added.
- `MakerDataClient::all_pages(request, timeout)` replaces `all_maker_positions`. It
  pages `GetMakerPositions`, `GetMyTrades` and `GetMyQuotes` history.
- Market `products` list only the pair's products for that market's side.

### Breaking: server frames

- `TokenInfo.role` is `Quote {}` or `Underlying { size_rule, strike_tick, quote_mints }`.
- Quote-liability caps use one `QuoteLiabilityCapInfo` with
  `policy: Unconfigured | Unlimited | Limited { max_liability, headroom }`.
  `MakerQuoteLiabilityCapInfo` is removed.
- `CapError` adds `QuoteLiabilityCapExceeded` and `MakerQuoteLiabilityCapExceeded`
  for cash-settled spread liability.
- `QuoteCheck.verdict` is `Admissible | Rejected { cap_detail }`.
  `EarnAssetSummary.apr` is `Unavailable | Available { min, max }`.
- `QuoteRefreshRequested.reason` and `QuoteExpired.reason` are
  `QuoteExpiryReason::{Expired, ExpiringSoon}`. `RfqSkipped` drops its string
  `reason`; `cap_detail` is required and names the failing cap.
- `AuthError.message` and `QuoteRejected.message` are required strings.
  `MakerPositions.unrenderable`, `MmSummary.unrenderable_positions` and
  `TokenCaps.{markets, quotes}` are always present.
- `TradeExecuted.stats_delta`, `MakerMarketInfo.stats` and `MarketStats` are removed.
- `BatchQuoteResult` is `Acknowledged | Rejected`, and its `order_id()` no longer
  returns `Option`. `ChainEventMessage::identity()` no longer returns `Option`.

### Breaking: HTTP

- `Venue.max_quotes_per_rfq` and `max_active_rfqs_per_taker` are
  `CountLimit::{Unlimited, Limited { value }}`.
- `Venue` adds `protocol_fee_bps_premium` and `protocol_fee_bps_volume`.
- `Vault.capacity` is `VaultCapacity::{Unlimited, Limited { cap_limit, remaining }}`;
  the top-level `cap_limit` is removed. Nullable vault fields and `metadata` are
  always present.
- `VaultPosition` gains required `product`.

### Vaults

- Vaults trade spreads: `VaultSpreadTerms` and `VaultManager::{open_spread_as_taker,
  open_spread_as_maker, open_spread_with_vault_holder}` (opcodes 78, 79, 80).
  `VaultSale.terms` is `OptionTerms`, verified as `VaultSaleTerms::{Physical, Spread}`.
- Vault opens use the deployment's checked `GlobalConfig.hot_authority` as fee
  payer and account 0.
- Vault spreads settle into the vault quote ATA.

### Added

- `physical_premium` returns the contract's gross, fee and net split for a covered
  call or cash-secured put. `SpreadTerms::premium` does the same for spreads.

## 0.5.7

- `WsErrorCode` gains `InsufficientCollateral` (wallet taker cannot fund the RFQ's collateral; rejected before broadcast) and `TimeOverflow` (a deadline outside the representable range).

## 0.5.6

- Add vault-owner lifecycle builders and RPC resolution for prices, proposals, recipients and second-leg rolls; add own-maker settlement, including vault writers, with TS instruction parity fixtures. Snapshot types now include vault ownership flags, settlement price, fee recipient and governance nominee.

- Add settlement/unlock ATA sequences, owner/staging RPC guards and four-way token-program goldens; keep general position decoding tolerant and validate flags only for settlement.

## 0.5.5

- Allow funding Open positions after market finalization.
- Breaking: `VaultView.staging` preserves the account slot; `next_step` waits for unstaging before equity or cycle finalization.

## 0.5.4

- `MakerDataClient::subscribe_messages()` receives owner-direct `PositionUpdated`, `TradeExecuted` and `MakerCapsUpdated` after summary recovery, without replacing the quote session. Up to four data sessions per owner.

- `chain`: typed `PositionSnapshot` funding/settlement builders, explicit `wsol::build_wrap_sol_ixs` wrapping and checked premium-token balance decoding. `chain-rpc`: `maker_snapshot` batches positions, premium ATAs and unique markets in chunks of 100; `maker_open_positions` discovers Open/Funded positions directly on chain for startup/manual recovery. `fetch_accounts` and `rpc()` expose batched and advanced reads.
- `chain-rpc`: `maker_deposit`, `maker_withdraw`, `fund_position` and `send_instructions_with_options` retain confirmation semantics: `Ok` requires confirmation at the client commitment and on-chain failure returns `Err`. `with_confirmation_ws_url` (`ws-client`) selects signature subscriptions; without it, conveniences retain the legacy RPC confirmation fallback. Only `send_instructions_with_blockhash` is submit-only and accepts a shared batch blockhash; `signature_statuses` checks chunks of 256. With `ws-client`, `confirm_signatures` waits on Solana signature subscriptions and reconciles unresolved signatures with one batched status pass on WS failure/deadline; pending remains unknown.

- `ws::maker::QuoteOutcomeTracker` tracks a sent order from `subscribe_messages()` without a task: pending, acknowledged, selected, typed rejection, fill details, expiry, cancellation or RFQ loss. Epoch changes, deadlines and stream gaps/closure yield `Unknown`; reconcile through `GetMyQuotes` / `GetOrderStatus` after reconnect. A filled `RfqClosed` can precede `QuoteFilled`.
- Breaking, `http`: optional `reqwest` moves from 0.12 to 0.13 (`json`, `query`, `rustls`). Rustls uses the platform verifier for system trust and the reqwest 0.13 crypto-provider selection. `HttpClient::with_client` now takes a 0.13 client.

- `VaultSwapKind::RecoveryStage` builds recovery staging halves with MAIN valuation; `verify_vault_swap` accepts served recovery requests with a stage step.
- Breaking, wire: `WelcomeData` carries `min_quote_validity_seconds` and `settlement_buffer_seconds`. `QuoteBuilder::welcome(&WelcomeData)` applies them as `venue(&Venue)` does from HTTP, without the `http` feature.
- `decimal` feature: exact `rust_decimal` views. `Strike::to_decimal`, `Price::to_decimal`, `Price::from_decimal_floor`, `Quantity::to_decimal(decimals)` and `Quantity::from_decimal_floor(units, decimals)` (rounded down; `None` when negative or out of range).
- `MakerDataClient::all_maker_positions(filter, timeout)` pages `GetMakerPositions` to the end, for an `MmSummary` with `positions_has_more`.
- Curator PT router: pure Jupiter/Exponent adapters, v0 fit and staging plans, RPC/Jupiter execution and simulation (`chain-rpc` + `http`), oracle quote screening, backend verified submission, and held-option funding needs. `VaultAccount` now exposes `active_expiry`.

- Breaking, `chain::vault`: vault prices come from `PriceRoute` accounts (`["price_route", mint]`) instead of the oracle source's Pyth feed. `PriceRoute::{parse, from_account}` decodes one, `PriceRoute::accounts(address, shard)` lists one price leg, and `VaultManager::price_section(main, second, shard)` builds the pair's section. `process_equity`, `process_idle_withdrawal` and `apply_update` take the price section instead of two price-update accounts. `VaultAddresses::{main,second}_oracle_source` become `{main,second}_price_route`; `oracle_source_pyth_feed` and `VaultChainError::MissingPythFeed` are removed (`VaultChainError::PriceRoute` is new).
- Breaking, `chain::vault`: swaps run as 1–4 hops through programs the `SwapVenues` registry (`["swap_venues"]`, `VaultAddresses::swap_venues`) lists; every swap instruction ends its fixed accounts with the registry (read-only) and each hop is `program, source, destination, accounts..`. `VaultSwapPlan { price_section, amount_in, minimum_out, valid_until, hops: Vec<VaultSwapHop> }` replaces `VaultSwapRoute`; `MAX_VAULT_SWAP_HOPS` is new, and `JUPITER_V6_PROGRAM_ID` / `DEVNET_SWAP_ROUTER_ID` are removed (the program's venue registry decides). `VaultSwapIntent` takes `price_routes: PairPriceRoutes { main, second, shards }` instead of `price_feeds` and `router`; each served price leg must equal its route's accounts on a configured shard (`VaultIntentError::PriceSection` replaces `PriceUpdate`), the served hops must chain the input leg through transit ATAs to the output leg, a leg ATA may appear only as the first source or last destination, a hop may carry the vault's canonical ATAs of other mints as scratch but never the share mint or the vault's share ATA, and no hop account may make a fixed or hop-program account writable, except the pair and staging mints (an Exponent `merge` burns the PT mint, an SY mint or redeem writes the staging mint; the vault is never a mint authority) and the price section (the program reads both prices before the first hop). Between the compute budget and the swap the served transaction may carry setup: an idempotent ATA the fee payer creates for the vault on a mint other than its legs and share mint (transit or scratch), and `UpdateStakePoolBalance` on the SPL or Sanctum multi-validator stake-pool program for a pool one of the vault's price routes pins; anything else fails with `VaultIntentError::Setup` (new). `amount_in` is the most the input leg may spend; minimum output and drift apply to the actual spend and gain.
- `http`: `Vault.staging: Option<VaultStaging { mint, from_leg: VaultLeg, amount, staged_at, generation }>` is the leg balance the vault holds in another mint's ATA, pending return to a leg; `generation` names the open slot.
- Staged swaps: `SwapQuoteResultData.staging: Option<VaultStagingStep>` (`stage` / `unstage`) marks half of a swap split over two transactions through a staging mint; after a confirmed stage, request the same swap again for the unstage. `VaultSwapKind::Staging { step, leg: VaultLeg, asset: VaultStagingAsset { mint, token_program } }` builds `VaultStagingSwap` (price section: the leg's route, then the staging mint's). Breaking: `PairPriceRoutes.staging: &[PriceRoute]` lists the staging mints the operator accepts (empty refuses staged swaps). `verify_vault_swap` checks a stage against the request's input leg and amount, and an unstage against its output leg; an unstage's input is what was staged, and `min_output_floor` does not apply to a stage. A hop may write the staging mint.
- Breaking, staged swaps v2: `VaultStagingSwap`'s header is 36 bytes (`generation u64` at 27, `hop_count` at 35) and `VaultSwapKind::Staging` carries `generation` (the vault's `staged_generation + 1` to stage, the open slot's generation to unstage; the program refuses others with 1106 `VaultStagingGenerationMismatch`). `VaultAccount.staging: VaultStagingState { generation, open: Option<VaultStagedSlot { mint, from_leg, amount, staged_at }> }` decodes the slot; a nonzero `staged_kind` fails with `VaultChainError::UnknownStagedKind`, an unknown staged leg with `UnknownStagedLeg`. `VaultSwapIntent.account` is the vault as read before the request: `verify_vault_swap` checks the staging half against its slot and refuses a stage while a slot is open (no top-ups), an unstage with nothing staged, of another mint or of less or more than the whole staged amount, and a served generation other than the slot's.
- Price-route bricks: `PriceRoute` is 688 bytes and decodes into `PriceRoute { mint, max_skew_secs, bricks: Vec<PriceBrick> }`, at most `MAX_PRICE_BRICKS` (6) of `PriceBrick::{Pyth(PythBrick { feed_id, max_age_secs, min_band_ppm }), AccountRatio(AccountRatioBrick), MaturityDiscount(MaturityDiscountBrick), ClampMax { max }, GrowthCap(GrowthCapBrick)}`. A leg's accounts are the route, then per brick the Pyth push-oracle account on the shard or an `AccountRatio`'s account and its owner's `ProgramData` (a PT leg: Exponent vault, Exponent `ProgramData`, pool, pool `ProgramData`); a route whose bricks need other than its `account_count` accounts fails to parse. A served `UpdateStakePoolBalance` must name the account of one of the routes' `AccountRatio` bricks.
- Breaking, second-leg roll: `VaultAccount.second_leg_generation` counts applied rolls and `VaultManagerArgs.second_leg_generation` names the generation its `second_mint` belongs to. `VaultManager::ensure_current(&VaultAccount)` fails with `VaultChainError::SecondLegRolled` once the vault's second leg moved on, and `VaultManager::refresh(&VaultAccount)` rebuilds the second mint, ATA and price route (returns whether it rolled). `VaultSwapIntent.account: VaultAccount` replaces `staging`, and `verify_vault_swap` refuses a manager the vault rolled past. `VaultGovernanceUpdate::SecondLeg(new_mint)` (kind 6) is proposed with `propose_update` and applied with `VaultManager::apply_second_leg(proposal_payer, new_mint, price_section)` (the actor signs and pays the new ATA; pass the price section only while the old second ATA holds dust); `apply_update` refuses kind 6.
- Wire: `SwapQuoteResultData` drops `main_price_update` / `second_price_update`; the served transaction carries the price section.
- Breaking, `chain::vault`: a hop's wire header is `account_count u8 | data_len u16 | amount_offset u16` (`u16::MAX` = none). `VaultSwapHop::amount_offset: Option<VaultSwapAmountOffset { offset, num, den }>` is new: on a hop after the first, the program writes `floor(((received + 1) * num - 1) / den)` (the amount its source received earlier in the swap, scaled; `num == den` writes it unchanged) as u64 LE at `data[offset..offset + 8]`; a set offset is followed on the wire by `scale_num u64 | scale_den u64`, and both must be nonzero. `MAX_VAULT_SWAP_ROUTE_ACCOUNTS` (64) now caps CPI accounts per hop; `MAX_VAULT_SWAP_PATH_ACCOUNTS` (128, new) caps the sum over hops of CPI accounts plus 4, duplicates counted.

## 0.5.3

- `http`: `Vault.metadata: Option<VaultMetadata>` (`name`; optional `curator`, `strategy`, `description`, `website`, `twitter` handle and `logo_url`) carries the operator-curated display fields `/api/v1/vaults` now serves. They are display only; `governance` stays the authority.
- Breaking, `http`: `Vault.performance` is `Option<VaultPerformance>`, a struct (`capital_generation`, `computed_at`, `covered`, `returns` 7d/30d/90d/all as `WindowReturn`, `apy_30d`/`apy_90d`, drawdown, cycle stats) replacing the `status`-tagged enum; `TrackRecord` is removed. `Vault` gains `capacity`, `created_at`, `generation_started_at`, `tvl_usd_1e9` + `price_time`, `premium`, `fees`, `depositors_in_generation`; `HttpClient::vault_exposure(pda)` reads `/api/v1/vaults/{pda}/exposure` (`VaultExposure`). HTTP fixtures are the backend's golden files.

- Breaking, wire: `QuoteFilledMessage` carries `market_pda`, `position_type` and `expiry_ts: Option<SystemTime>` (Unix seconds; `None` when the server no longer knows the market, then resolve it from `market_pda`), so a fill is attributable without the RFQ.
- `QuoteBuilder::venue(&Venue)` (`http`) sets `min_valid_until = now + min_quote_validity_seconds` and refuses a `valid_until` inside the settlement buffer (`QuoteBuildError::ValidUntilWithinSettlementBuffer`); `.min_valid_until(...)` stays for callers without HTTP. The quoting examples use it.
- `Price::as_decimal()`, `Strike::as_decimal()`, `Quantity::to_units(decimals)` and `total_premium_quote_atoms(price, quantity, underlying_decimals, quote_decimals)` (the contract's `scaled_quote_amount`, same floor rounding).
- `MarketDecimals` / `TokenDecimals`: underlying and quote decimals by `market_pda`, filled from `MarketDescriptors` responses.
- `DEVNET_API`, `DEVNET_WS`, `MAINNET_API`, `MAINNET_WS` (`network` module): the public origins; examples default to `DEVNET_WS`.

## 0.5.2

- Breaking: `ManagedWsConfig::new(url, hello, signer, auth_pubkey)` and `new_async(url, hello, signer, auth_pubkey)` take the maker owner explicitly; `with_auth_pubkey` is removed. The signer must be the owner's registered quote-signing key (which may equal the owner key).
- Breaking: `QuoteBuilder` requires `.maker_owner(owner)` (no signer-key fallback) and `.min_valid_until(now + min_quote_validity_seconds)`; missing values are `QuoteBuildError::Missing`. `valid_until` before the floor fails with `ValidUntilTooSoon`, after the market expiry with `ValidUntilAfterMarketExpiry`. `preimage_args()` takes no argument. `RfqBinding::market_expiry()` is new.
- Breaking: `MakerQuoteClient` quotes only in an explicit epoch: `quote_in_epoch`, `replace_in_epoch`, `batch_quotes_in_epoch` and their `try_` forms replace `quote`, `replace_quote`, `batch_quotes`. `ManagedWsHandle::try_send_in_epoch` is new. `VaultOperatorClient` likewise replaces `quote`, `try_quote`, `replace_quote`, `batch_quotes` with `quote_in_epoch`, `try_quote_in_epoch`, `replace_in_epoch`, `batch_quotes_in_epoch`.
- Breaking: `ManagedWsEvent::Disconnected { close: Option<ServerClose> }` carries the server's close frame; `WsClient::server_close()` returns it after `next()` ends. `ServerClose { code, reason }` keeps the raw code; `close_code()` decodes it to `Option<CloseCode>`. After a server error frame that ends the session (e.g. `auth_timeout`, `session_replaced`), the managed client leaves `Ready`, stops writing without sending its own Close, and waits up to one second for the server's close frame outside the auth and readiness deadlines. Every opened connection emits exactly one `Disconnected`, before `Terminated` when the client stops, including `close()` and a session panic.
- Recovery reads follow the endpoint: `/maker` reads `GetActiveRfqs` and `GetMyQuotes { scope: Live }`, `/maker/data` reads `GetMmSummary`; `/vault` is unchanged.
- `broadcast_buffer` defaults to 4096 (was 64). A gap on the quote endpoint reconnects, and cancel-on-disconnect then removes the session's active and retained non-winning quotes; selected and executing orders keep their lifecycle.
- `chain::ix::build_update_quote_signing_ixs` with `UpdateQuoteSigningIxArgs` builds `UpdateMakerQuoteSigning` for key rotation.
- Wire: `QuoteRejectReason::{RateLimited, TradingPaused}`; `AuthRequiredAction::ReadMakerData`; `DbFeature::{MmSummary, MyQuotes, MyTrades}`; `CloseCode` (`from_code`, `code`, `reason`) for server close frames 4000–4005; `SwapQuoteResultData` carries `main_price_update` / `second_price_update`; `WsChannel::Positions` is removed.
- Breaking, wire: `RfqRequest` (replacing `client_request_id`, still the idempotency key), `AcceptQuote` and `SubmitSignedSponsoredTx` require `request_id`; each gets one `ServerMessage::CommandAccepted(CommandAcceptedData { request_id })` or `RequestError`, and `send_await` correlates both (an `RfqRequest` no longer waits for `RfqCreated`). `RfqCreatedData.client_request_id` is renamed `request_id`. `RequestErrorEnvelope.delivery: Option<Delivery>` (`NotForwarded` / `Unknown`) marks submission failures; `NotForwarded` covers only that attempt. `ServerError::Generic.code` and `AuthErrorData.reason` are `WsErrorCode`.
- Breaking, `vault`: `VaultOperatorClient::rfq_request`, `accept_quote` and `submit_signed_sponsored_tx` return `Result<(), VaultRequestError>` and resolve on the receipt; `VaultRequestError::delivery()` exposes the rejection's delivery. `swap_status(execution_id)` sends `GetSwapStatus` and returns `SwapStatusMessage { state: SwapExecutionState }`; terminal outcomes are also pushed as `SwapSettled`.
- Wire, breaking: `SponsoredTxToSignData` and `SwapQuoteResultData` carry `last_valid_block_height: u64` (JSON number), the exact height the served transaction's blockhash is valid through.
- `vault` + `http`: `VaultFleet::discover(VaultFleetConfig)` follows the vault catalog for one operator key — a `/taker` session subscribed to `vaults` re-lists on each (re)subscription and `VaultCatalogChanged`, never on a timer — and publishes `FleetListing::{Pending, Listed, Failed}` on `listings()`. `Listed` is published only while the feed is live: a feed that does not subscribe within `with_timeout` (default 5 s), or that stays silent for two liveness probes (`Ping` every timeout), publishes `Failed` and reconnects with backoff from `with_retry` (default 5 s) up to 60 s; a failed listing retries after `retry`. Every write and each listing are bounded by the timeout, listings run alongside the socket, and a listing still in flight when the feed dies is dropped unpublished. Both intervals are clamped to 100 ms..=60 s. `HttpClient::delegated_vaults(delegate)` reads `GET /api/v1/vaults?delegate=` (current, unexpired grants only). `ws::auth::validate_wallet_auth_challenge` checks a `StartAuth` challenge.
- `vault` + `chain-rpc`: `VaultOperatorClient::sell_rfq(chain, &VaultSale, epoch, gate, &mut impl SaleDesk)` drives a vault sale: `RfqRequest`, quotes offered to `SaleDesk::take`, `AcceptQuote`, the served transaction verified against the counterparty loaded from chain and signed, `SubmitSignedSponsoredTx`. It returns `SaleOutcome::{Unfilled, Submitted(SignedSale)}`; `SignedSale` has the participant signature and served `last_valid_block_height`, not a transaction id because the keeper cosigns and submits. `SaleError::in_flight()` returns the participant-signed sale a failure may have left with the keeper. The market PDA must be canonical for `VaultSale::market`. `VaultSale::window` bounds quote collection including `take`, then serving plus `writer`, verification and signing; a stalled hook ends with `SaleError::TimedOut(SaleStage::{Take, Sign})` before anything is signed.
- `SendGate` / `Ungated`: the bot's admission for driver sends, enqueued under the gate's lock. Breaking: `swap_submit` is replaced by `swap_submit_in_epoch(payload, epoch, gate)`. `VaultRequestError::Gated` is new, and `delivery()` also classifies local failures: refusals before the write are `NotForwarded`, possibly written commands `Unknown`.
- `chain`: `Counterparty::load(&ChainClient, owner)` (`chain-rpc`) resolves a quote's maker as a holder vault or an external maker. `MarketInfo`, `MakerInfo` and `PositionInfo` decode with `from_account(&Account, &program_id)`, checking the owner and header; market and maker also check the exact layout length and version 1. Breaking: `MarketInfo` gains `expiry_ts`, `is_put` and `is_finalized`, and rejects unknown flags. `VaultAccount::from_account` checks the owner, and `VaultAccount` decodes `open_positions`. `ChainError::{Vault, Identity}` and `VaultChainError::Owner` are new. The account decoders need `chain`, not `chain-rpc`.
- Breaking, `chain::vault`: `VaultSwapIntent` takes `price_feeds: PairPriceFeeds { main, second, shards }` instead of explicit price-update accounts. The served `main_price_update` / `second_price_update` must be a configured shard of the pair's feed (`VaultIntentError::PriceUpdate`) and are verified once.
- `chain-rpc`: `ChainClient::unfunded_positions(&vault)` returns the vault's maker positions still `Open`, and `pending_capital_requests(&vault)` returns its nonzero queued deposits and withdrawals (`chain::vault::PendingCapitalRequests`). Both read program accounts (`getProgramAccounts` with size and memcmp filters on the vault) and decode each with the checked decoders; a malformed account is an error. `VaultRequest::from_account` checks owner and size. Breaking: `PositionInfo::from_account` requires the current 424-byte, version-2 layout.
- Maker-authenticated network examples require `ACTA_MAKER_OWNER`; the quoting examples read the minimum quote validity from `GET /api/v1/venue` and need the `http` feature.

## 0.5.1

- `ServerMessage::ReferenceChanged` now reaches `/maker/data` sessions with the matching backend release, so `MakerDataClient::subscribe_reference_changes()` yields there.
- README fact fixes: the quote rate limit is per connection; `CancelRfq` is documented on the `/vault` taker path (`OPEN_TAKER`); `VaultCatalogChanged` is not sent on `/vault`, reaches `vaults` subscribers on `/maker` quote and taker sessions, and is best-effort; ETag revalidation covers venue, token and market reads only; each example's environment variables; the funding instruction is named `DepositFundsToPosition`.

## 0.5.0

- `ServerMessage::VaultCatalogChanged(VaultCatalogChangedData { vault_pda })` goes to `vaults` subscribers after a vault is created, re-delegated or closed; re-list vaults on it.
- Breaking: `VaultSwapRoute` and `VaultSwapIntent` take `router`, the swap router pinned by the target program build (`JUPITER_V6_PROGRAM_ID`; the devnet build pins `DEVNET_SWAP_ROUTER_ID`).
- Breaking: vault instruction opcodes follow the contract's contiguous renumbering; instructions built by 0.4.3-vaults.1 are invalid against the current program.
- Removed, breaking: vault signing has one path. `VaultOperatorClient::sign_sponsored_tx` / `sign_swap` (byte-equality against an expected message), `sign_sponsored_tx_unverified` / `sign_swap_unverified`, `ws::vault::sign_transaction_base64` / `sign_transaction_base64_unverified`, `ensure_deadline_ahead` and `VaultTxError::{InvalidBase64, MessageMismatch, Malformed, UnsupportedVersion, SignerNotRequired}` are gone. Transaction decoding errors arrive as `VaultTxError::Intent(VaultIntentError::…)`, and `VaultIntentError::SignerNotRequired` is new.
- Features, breaking: `vault-chain` is removed. `chain::vault` comes with `chain` (which now pulls `base64`, not the WebSocket stack); `vault` implies `chain`.
- `VaultManager`, breaking: `process_deposits` takes any iterator of `impl Into<DepositPayout>` and `process_withdrawals` one of `impl Into<WithdrawalPayout>`, so `&[Pubkey]` works as is. `process_final_withdrawal` takes `impl Into<WithdrawalPayout>`. Override a blocked canonical ATA with `DepositPayout::new(user).refund_to(..)` / `.shares_to(..)` and `WithdrawalPayout::new(user).shares_back_to(..)`. `share_return_account(kind, user)` gives the fallback share account the program creates with seed under the actor. The `_with_destinations` / `_with_share_destination(s)` builders are removed. `deposit_batch_shape_with_destinations` / `withdrawal_batch_shape_with_destinations` are renamed `deposit_batch_shape` / `withdrawal_batch_shape`.
- `VaultAccount` decodes the 712-byte vault: `capital_fallback_delay_secs`, `closing_started_at`, `boundary_equity` and `boundary_shares`. Deposits and withdrawals are priced at the boundary pair; `last_share_price` is display-only.
- Reference data, breaking: `HttpClient::venue()` (`GET /api/v1/venue`: program id, minimum quote validity, settlement buffer, quote refresh lead, RFQ timeout bounds, signature timeout, per-RFQ and per-taker limits, pre-expiry cutoff), `HttpClient::tokens()` (`GET /api/v1/tokens`, `BTreeMap<mint, TokenInfo>`) and `HttpClient::markets(&MarketFilter)` (`GET /api/v1/markets?underlying=&quote=&expiry=&is_put=&active=`, `Vec<MarketInfo>`; `active` defaults to `true` on the server; `active: Some(false)` returns every market the server holds in memory, so finalized history covers only markets finalized since the server started.) Reads revalidate with `If-None-Match` and reuse the cached body on 304, so bots can poll freely. `http::Market`, `http::Tokens` and `http::TokenDetails` are removed; `HttpError::Decode` is new.
- `TokenInfo` is one shape on both transports: `mint`, `symbol`, `decimals`, optional `oracle_feed_ids`; underlyings add `size_rule`, `strike_tick` and `quote_mints`. `size_rule` is now `Option`. WS `TokensData` carries `tokens: Vec<TokenInfo>` (no `underlyings` / `quotes_by_underlying`). `MarketInfo` gains `status` (`MarketStatus::{Active, Closed, Finalized}`) and optional `settlement_price`.
- `GetTokensMessage` and `GetMarketDescriptorsMessage` lose `active_only`: the server always answers from its active snapshot. `default_true` is removed.
- `ServerMessage::ReferenceChanged(ReferenceChangedData { tokens_etag, markets_etag })` is pushed to every session when a reference snapshot changes; `subscribe_reference_changes()` on `ManagedWsHandle`, the maker data and quote clients and `VaultOperatorClient` yields only these.
- Checked signing for server-built vault transactions (`vault`): `VaultOperatorClient::verify_and_sign_sponsored_tx` and `verify_and_sign_swap`, plus `chain::vault::verify_vault_open(&SponsoredTxToSignData, …)` / `verify_vault_swap`, which return a `VerifiedTransaction` to `sign`. The expected instructions are rebuilt locally from `VaultOpenIntent` (`Sale` = `OpenPositionForVaultAsTaker`, `BetweenVaults` = `OpenPositionBetweenVaults`, `Fill` = `OpenPositionForVaultAsMaker`) with `VaultTradeTerms`, or from `VaultSwapIntent` (`VaultSpotRebalance`, `RecoveryConvertToMain`, `ClosingConvertToMain`); a served minimum output below the operator's own `min_output_floor` is rejected even when it fits the quote's slippage. Fee payer, signers, compute budget (`ComputeBudgetBounds`), every account with its signer/writable flags, data, canonical idempotent ATA creates, the maker's Ed25519 quote signature and the bound order id must match; router route accounts are accepted only in the swap's route tail (at most 64, no signer, no payer, no read-only vault account made writable). v0 lookup tables resolve from the tables passed in; `ChainClient::address_lookup_tables` fetches active ones and fails with `ChainError::MissingLookupTable` or `ChainError::LookupTableDeactivated`. `VaultIntentError` names the first mismatch.
- `VaultManager::fund_maker_position(&VaultPositionRef)` encodes `VaultFundMakerPosition` (opcode 43) for a position the vault holds; the funding mint is the settlement leg (call: quote, put: underlying) and the vault ATA is picked by mint.
- Swap verification compares the served minimum output with `floor(quoted_out * (10000 - slippage_bps) / 10000)`, the router's rounding; quotes whose division leaves a remainder no longer fail with "minimum output exceeds the requested slippage".
- `VaultManager` encodes `open_position_as_taker`, `open_position_as_maker`, `open_position_with_vault_holder` and `swap` in the current contract layouts (legs picked by mint; mint/program slots in market order).

## 0.4.3-vaults.1

- The `http` feature adds `http::HttpClient`, a read-only client for the public `/api/v1/vaults`, `/api/v1/vaults/{pda}` and `/api/v1/markets` routes with wire-exact `Vault` and `Market` types.
- `can_maker()` accepts governance with a current `SIGN_MAKER_QUOTES` grant. The backend requires an active primary-delegate grant even when governance and delegate share a key; revoked or expired grants cannot quote.

- `SwapQuoteData` carries `direction: VaultSwapDirection` (`main_to_second` / `second_to_main`) instead of `input_mint` / `output_mint`.
- `RfqRequest`, `AcceptQuote`, `SubmitSignedSponsoredTx` and `CancelRfq` now wait for a Ready session like other trading messages.
- The `vault-chain` feature adds `chain::vault`: `VaultManager` builds `SetAcceptingDeposits`, `ProcessVaultEquity` (and the idle-withdrawal variant), `ProcessDeposits`, `ProcessWithdrawals`, `ProcessFinalWithdrawal` and `FinalizeVaultCycle`; batches are capped at `VAULT_CAPITAL_BATCH_USERS` (three users fit the 1232-byte packet) and sized with `vault_capital_batch_compute_units` over `deposit_batch_shape_with_destinations` / `withdrawal_batch_shape_with_destinations`.
- Vault governance instructions: `propose_update`, `apply_update`, `cancel_update`, `rotate_delegate`, `disable_delegate`.
- `VaultAccount` / `VaultRequest` decoders, `oracle_source_pyth_feed` and `pyth_price_feed_account`.
- Crank decision `next_step`, `WindowTracker` and `plan_withdrawals`; `examples/vault_capital.rs` runs the cycle over RPC.
- Checked transaction signing decodes once, compares the locally approved message before deadlines, and preserves other signature slots for legacy/v0 transactions.
- `VaultSwapMode::Closing` encodes `closing` for governance-controlled terminal second-to-main conversion; normal maker/RFQ messages are unchanged.
- Projection adjacency rejects older, duplicate and wrapped versions; the operator example keeps its cursor monotonic.
- Concurrent vault swap failures retain their own correlation, including out-of-order `trading_paused`.
- Vault grants clear on connection end, failed recovery, or task panic. `VaultOperatorClient::can_maker()` / `can_taker()` require Ready and the current connection grant; reconnect replaces grants.
- The `vault` feature adds `VaultOperatorConfig` / `VaultOperatorClient` on `/vault`: `StartVaultAuth` signs with the operator key on each reconnect (never `ResumeAuth`); taker reads reconcile on every auth and maker reads when the delegate may quote; `sign_quote` uses the vault as `maker_owner`; `sign_sponsored_tx` / `sign_swap` check the expected message and reject expired deadlines locally (`_unverified` variants skip the message check); `swap_quote` and `swap_submit` correlate; `subscribe_projections()` streams `VaultProjectionAdvanced`; `MakerWsEndpoint::Vault` and `ManagedWsHandle::vault_auth()` expose the path.
- Vault-only wire types: `StartVaultAuth`, `SwapQuote`, `SwapSubmit` (`ClientMessage`); `VaultAuthSuccess`, `VaultProjectionAdvanced`, `SwapQuoteResult`, `SwapSubmitResult` (`ServerMessage`); `WsEndpointKind::Vault`, `WsChannel::Vaults`, `VaultOperatorKind`, `VaultDelegatePermissions`, `VaultSwapMode`, and `VaultSwapDirection`. Makers are unchanged.

## 0.4.3 - 2026-09-18

- Native SOL funding reads the maker and position ATAs in one RPC when both are needed. Rent, fee reserve and final wallet-budget checks are preserved.
- Settlement amount calculation cancels decimal scales before multiplication, avoiding intermediate overflow when the result fits in `u64`.
- Decode the on-chain `Closed` position status.
- Add optional `GlobalStats.usd` with separate notional and premium totals as decimal dollar strings, plus the number of priced confirmed trades. Older snapshots without USD values remain readable.
- Network examples load a Solana keypair file, support a separate maker owner, and complete the Hello → Welcome → StartAuth handshake. README includes setup and run commands.

- `QuoteExpiry::to_system_time` returns `Option<SystemTime>` and `From<QuoteExpiry> for SystemTime` is removed. Use `expiry.to_system_time().ok_or(...)` instead of an infallible conversion. Out-of-range wire timestamps retain their exact u64 value and no longer panic; `remaining_from` returns `None` for them.

- Derive and verify the RFQ market PDA before quote signing, including program, chain, option type and collateral/settlement mints. `RfqBinding::from_broadcast` uses the SDK's Acta program; `from_broadcast_for_program` accepts an explicitly configured deployment ID. Neither path trusts the endpoint to select the program.
- Validate the canonical maker authentication challenge before calling local or asynchronous signers, including reconnects and mid-session challenges. Raw-client examples use the same validator. Order signing bytes are unchanged.
- Decode referral counters as `u64`, matching the server and accepting its full range. Client code with explicit `i64` annotations must update those annotations.
- Ignore unknown subscription channels during recovery instead of sending `Unsubscribe("unknown")`. Unknown trading states still reject.

## 0.4.2 - 2026-09-10

- `managed_quote` sends with its recovered epoch, so stale quotes cannot cross a reconnect.
- Examples use maker-owner authentication and skip quotes beyond market expiry.

## 0.4.1 - 2026-09-10

- Shutdown drops queued data-lane frames even when the control lane is full; concurrent and cancelled `close()` waiters still await session shutdown.
- Typed indicative responses require Ready at enqueue and cannot cross a reconnect; public API and wire format are unchanged.

## 0.4.0 - 2026-08-31

- **Breaking:** `Welcome.server_time_unix_ms`, `AuthSuccess.expires_at`, `RfqBroadcast.sent_at_unix_ms` (server emission time), and `instruction_index` on all six known chain events are required; missing/null values reject. Timestamp units and protocol version are unchanged; credential expiry applies to resume, not socket lifetime. Chain-event identity is `(signature, instruction_index)`; only unknown variants lack an SDK identity.
- Quotes and cancellations share FIFO. `CancelQuoteAck` requires `request_id`, `rfq_id`, and `cancelled_order_ids`; lifecycle `QuoteCancelled` never resolves cancellation awaits. `CancelRfq` is send-only: `send_await` returns `NoCorrelationKey`, and `RfqClosed` is lifecycle evidence.
- Quote clients default to COD. `with_cancel_on_disconnect(true)` requests `cancel_on_disconnect`; absent `Welcome` support terminates with `FeatureUnsupported`, and `QuoteCancelReason::MakerDisconnected` decodes it. `GapPolicy::EndpointDefault` reconnects Quote sessions and surfaces Data gaps; explicit policies and `low_latency()` remain available. COD runs after server disconnect handling.
- CancelAll and COD remove retained non-winners in locked RFQs; removed orders cannot return through rollback, selected orders remain, and single-RFQ CancelQuote rejects locked RFQs.
- **Breaking:** `auto_reconcile` and `with_auto_reconcile` are removed. Recovery is required before Ready; commands submitted from Ready, including raw calls and queries, bind to its connection epoch. Typed data requests capture readiness and epoch together.
- Desired subscriptions, including removals and empty mint scopes, survive reconnect, resume, and fresh auth; rejected changes roll back. A second pending mutation returns `SubscriptionPending`; trading mutations before Ready or from a stale epoch return `NotReady`; subscription ACK timeouts start after write.
- `initial_subscribe` defines the desired target, not a wire request: recovery uses a new request ID and explicitly replaces both mint scopes, including empty scopes.
- Lifecycle `rfq_version`, `order_version`, and `QuoteCancelled.order_ids` are required; malformed values no longer default to zero or empty.
- `GetMyQuotes.scope` is required: unpaged `Live` is the complete owner set and paginated `History` is separate. `MakerQuoteInfo.state` is required: `Active { rank, rfq_version }`, `Retained { rfq_version }`, `AwaitingSignature { rfq_version }`, `Executing { rfq_version }`, or `Historical { status }`; missing fields reject and `Default` remains explicit Live.
- `MakerDataClient` adds typed `GetOrderStatus`: `Pending`, `Confirmed { position_pda }`, or `Unknown`; `Unknown` does not prove no execution. `ActiveRfqInfo.taker` is part of the `order_id` preimage, allowing reconnect recovery from `GetActiveRfqs`.
- A separate writer prioritizes control frames over the FIFO data lane while reads continue. Stalled writes fail their ticket within `write_timeout` and reconnect; full lanes return `QueueFull` from `send()`/`send_await()`.
- `ManagedWsConfig::low_latency()` uses 2 s ping/pong, 1 s writes, larger queues, and `GapPolicy::Reconnect`.
- **Breaking:** `ManagedWsConfig::new` takes `Arc<dyn SignerLike + Send + Sync>` instead of a challenge closure and pubkey; it defaults to the signer key, `with_auth_pubkey` sets a delegating owner, and `ChallengeSigner` is removed.
- `UnrenderablePositionInfo.created_at` is required. `QuoteBuilder::maker_owner()` and `ManagedWsConfig::with_auth_pubkey()` support delegated quote/auth keys without `order_id preimage mismatch`.
- A session-task panic publishes `Closed { reason: SessionPanicked }` and `Terminated`, then reaches `close()`. `SendTicket` is `#[must_use]`; dropping it before dequeue cancels its send.
- `RateLimitReason::TooManyFailedOrdersPerRfq` is recognized; `AuthRequiredAction::QueryQuotes` is removed.
- `GetMakerPositions` and `GetMyQuotes` add keyset `cursor`/`cursor_id` pagination from the prior row's `(created_at, pda/order_id)`, avoiding the 500-row server clamp. `MyQuotes` adds `has_more`; unrenderable positions add `created_at`.
- `invalid_signature` retries with backoff and becomes terminal after three consecutive rejections; `maker_not_registered`, `invalid_pubkey`, `blacklisted`, and `session_replaced` remain terminal. An authenticated reconnect resumes with the server session and reaches Ready in a new epoch.
- `QuoteRejected.reason` is `CapExceeded(CapError)` with `current`/`limit`; `cap_code` and `cap_detail` are removed. `RfqSkipped` retains `cap_detail`; `CapError` adds retryable `CapsUnavailable` and raw-payload `Unknown` fallback.
- MSRV is Rust 1.89. `valid_until` is `QuoteExpiry` with whole Unix seconds on `QuoteMessage`, `ReplaceQuoteMessage`, `QuoteReceivedMessage`, `MakerQuoteInfo`, and `QuoteRefreshRequested::min_valid_until`; the wire format is unchanged and `SystemTime` truncates to the signed second.
- `MakerResponse` owns its payload; `payload()` is infallible, `into_payload()` consumes it, and `subscribe_messages()` exposes whole messages. `RfqBinding` and `QuoteBuilder` derive signed preimages and wire quotes from one RFQ/strike set; unavailable strikes fail locally.
- All timestamp serialization matches backend truncation: `TimestampSeconds<i64>` no longer rounds 36 further fields, filters, or `GetMyTrades` cursors.
- `broadcast_buffer` is slot-bounded by parsed `Arc<ServerMessage>` values and can grow beyond the old 64-slot / 128 MiB envelope. `Hello`, `StartAuth`, and initial subscriptions use fallible write paths; unserializable subscriptions are validation errors.
- `QuoteMessage::into_replacement(old_order_id)` supports HSM/remote signers and replaces local-key-only `sign_replacing`. Closing interrupts authentication and readiness waits.
- Added `MakerQuoteClient`, typed `MakerDataClient` responses, and `Connected → Authenticated → Reconciled/Ready`. Managed sends serialize once and report socket-write completion; limits match 32 KiB messages and 50-quote batches.
- Added connect deadlines, reconnect limits/jitter, session resume, and terminal rejection/replacement handling. First subscribers receive a bounded since-spawn backlog; inbound payloads share `Arc<ServerMessage>`. Unknown messages/errors/nested enums remain connected, and future batch results retain status and `order_id` correlation.
- Managed sessions fairly serve inbound traffic under sustained sends, reject oversized initial subscriptions, and stop when the last handle drops.
- **Breaking:** `ChainClient` RPC helpers are async and signer references require `Sync`; configure initial subscriptions with `with_initial_subscribe()`; `ManagedMessageReceiver::recv()` returns owned `ManagedInbound`; default features are empty and Tokio multi-thread is optional; extensible public enums are non-exhaustive and require fallback match arms.

## 0.3.0 - 2026-07-15

- **Breaking:** WebSocket payloads move to `acta_maker_sdk::ws::types`; managed startup and inbound messages return typed configuration and stream errors.
- Managed WebSocket requests add reliable correlation, bounded queues, gap detection, explicit quote/data endpoints, and no quote replay after reconnect. Transport defaults use TCP_NODELAY, bounded buffers, and connect/auth/pong/write deadlines.
- Added verified async Ed25519 signing, safer nonce/keypair handling, stronger domain types, account/settlement validation, reserve-aware native SOL funding, referral/invite types, and `solana-client` 3.1.14.

## 0.2.0

- Replaced `get_maker_balances` / `MakerBalances` with `get_mm_summary` / `MmSummaryData` (`caps`, `positions`, `active_quotes`, `markets`, `tokens`, `maker_pda`, `computed_at`); `MakerBalanceCapInfo` adds `decimals`.
- `PositionUpdated` adds owner-only `caps_snapshot: MakerCapsSnapshot`; `AuthSuccessData` adds `maker_pda: Option<String>`.
- Maker position, quote, and trade rows add underlying/quote `mint`, `symbol`, and `decimals`; `MakerPositionInfo.status` is `PositionStatus` (`none | open | funded | liquidated | settled`) and adds `settlement_price`.

## 0.1.0

- Initial release: typed `WsClient`; auto-reconnecting/authenticating `ManagedWs` with `send_await()`; order preimages and Ed25519 signing; atomic nonces; optional chain instruction builders; hex/base58 wire utilities.
