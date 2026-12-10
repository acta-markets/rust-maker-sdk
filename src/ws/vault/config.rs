use std::sync::Arc;
use std::time::Duration;

use crate::orders::SignerLike;
use crate::ws::managed::{ChallengeSigning, ManagedWsConfig};
use crate::ws::types::HelloData;

#[derive(Clone)]
pub struct VaultOperatorConfig {
    pub managed: ManagedWsConfig,
    pub request_timeout: Duration,
    pub(super) vault_pda: crate::Address32,
    pub(super) operator: Arc<dyn SignerLike + Send + Sync>,
    #[cfg(feature = "chain-rpc")]
    pub(super) capital_cycle: Option<super::CapitalCycle>,
}

impl VaultOperatorConfig {
    #[must_use]
    pub fn new(
        shapes: crate::ShapeSet,
        url: impl Into<String>,
        hello: HelloData,
        vault_pda: impl Into<crate::Address32>,
        operator: Arc<dyn SignerLike + Send + Sync>,
    ) -> Self {
        let vault_pda = vault_pda.into();
        let managed = ManagedWsConfig::new_with_signing(
            url,
            hello,
            crate::Address32::new(operator.pubkey_bytes()),
            ChallengeSigning::Local(Arc::clone(&operator)),
        )
        .with_vault_auth(vault_pda, shapes);
        Self {
            managed,
            request_timeout: Duration::from_secs(5),
            vault_pda,
            operator,
            #[cfg(feature = "chain-rpc")]
            capital_cycle: None,
        }
    }

    /// Run the vault's capital cycle beside the session, for as long as the client lives.
    #[cfg(feature = "chain-rpc")]
    #[must_use]
    pub fn with_capital_cycle(mut self, cycle: super::CapitalCycle) -> Self {
        self.capital_cycle = Some(cycle);
        self
    }

    #[must_use]
    pub fn with_managed(mut self, adjust: impl FnOnce(ManagedWsConfig) -> ManagedWsConfig) -> Self {
        self.managed = adjust(self.managed);
        self
    }

    #[must_use]
    pub const fn with_request_timeout(mut self, timeout: Duration) -> Self {
        self.request_timeout = timeout;
        self
    }

    #[must_use]
    pub fn vault_pda(&self) -> &crate::Address32 {
        &self.vault_pda
    }

    #[must_use]
    pub fn operator_pubkey(&self) -> crate::Address32 {
        crate::Address32::new(self.operator.pubkey_bytes())
    }
}
