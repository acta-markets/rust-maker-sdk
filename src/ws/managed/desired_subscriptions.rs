use std::collections::HashSet;

use uuid::Uuid;

use crate::Address32;
use crate::ws::types::{
    AddChannelsData, AddMintsData, MintScope, RemoveMintsData, ServerMessage, SubscribeData,
    SubscriptionChange, SubscriptionsMessage, UnsubscribeData, WsChannel,
};

/// The local target that a managed quote session re-establishes after every
/// authentication. It records one in-flight mutation so an explicit server
/// rejection can restore the immediately previous target.
#[derive(Debug, Default)]
pub(super) struct DesiredSubscriptions {
    current: SubscriptionSet,
    pending: Option<PendingSubscriptionChange>,
}

#[derive(Debug, Clone)]
struct SubscriptionSet {
    shapes: Option<crate::ShapeSet>,
    channels: HashSet<WsChannel>,
    underlying_mints: MintScope,
    quote_mints: MintScope,
}

impl Default for SubscriptionSet {
    fn default() -> Self {
        Self {
            shapes: None,
            channels: HashSet::new(),
            underlying_mints: MintScope::All {},
            quote_mints: MintScope::All {},
        }
    }
}

fn add_mints(scope: &mut MintScope, added: &[Address32]) {
    if let MintScope::Only { mints } = scope {
        for mint in added {
            if !mints.contains(mint) {
                mints.push(*mint);
            }
        }
    }
}

/// Dropping from `all` is refused by the server, so `all` stays as it is.
fn remove_mints(scope: &mut MintScope, removed: &[Address32]) {
    if let MintScope::Only { mints } = scope {
        mints.retain(|mint| !removed.contains(mint));
    }
}

#[derive(Debug)]
struct PendingSubscriptionChange {
    request_id: Uuid,
    previous: SubscriptionSet,
}

pub(super) struct SubscriptionRecovery {
    pub(super) unsubscribe: Option<UnsubscribeData>,
    pub(super) subscribe: Option<SubscribeData>,
}

impl DesiredSubscriptions {
    pub(super) fn from_initial(initial: Option<&SubscribeData>) -> Self {
        let mut current = SubscriptionSet::default();
        if let Some(initial) = initial {
            current.apply_subscribe(initial);
        }
        Self {
            current,
            pending: None,
        }
    }

    pub(super) fn wants_vault_feed(&self) -> bool {
        self.current.channels.contains(&WsChannel::Vaults)
    }

    #[must_use]
    pub(super) fn has_pending(&self) -> bool {
        self.pending.is_some()
    }

    /// Records a subscription mutation only after it entered the writer lane.
    /// The session actor serializes these calls while `pending` is populated.
    pub(super) fn begin(&mut self, change: &SubscriptionChange) {
        let previous = self.current.clone();
        match change {
            SubscriptionChange::Subscribe(data) => self.current.apply_subscribe(data),
            SubscriptionChange::Unsubscribe(data) => self.current.remove_channels(&data.channels),
            SubscriptionChange::AddMints(data) => self.current.add_mints(data),
            SubscriptionChange::RemoveMints(data) => self.current.remove_mints(data),
            SubscriptionChange::AddChannels(data) => self.current.add_channels(data),
            SubscriptionChange::RemoveChannels(data) => {
                self.current.remove_channels(&data.channels)
            }
        }
        self.pending = Some(PendingSubscriptionChange {
            request_id: change.request_id(),
            previous,
        });
    }

    /// Resolves only the active mutation. A matching request error restores
    /// the prior desired target; all successful subscription replies commit it.
    pub(super) fn resolve(&mut self, message: &ServerMessage) {
        let Some(pending) = self.pending.as_ref() else {
            return;
        };
        let request_id = match message {
            ServerMessage::SubscriptionUpdated(data) => data.request_id,
            ServerMessage::Reply(data)
                if data.error().is_some()
                    || matches!(
                        data.result,
                        crate::ws::types::ReplyResult::Subscribed { .. }
                            | crate::ws::types::ReplyResult::Unsubscribed { .. }
                    ) =>
            {
                data.request_id
            }
            _ => return,
        };
        if pending.request_id != request_id {
            return;
        }

        if matches!(message, ServerMessage::Reply(reply) if reply.error().is_some()) {
            self.reject_pending();
        } else {
            self.pending = None;
        }
    }

    fn reject_pending(&mut self) {
        if let Some(pending) = self.pending.take() {
            self.current = pending.previous;
        }
    }

    /// A disconnect makes the command outcome unknown. Keep its desired
    /// target for reconnect recovery, but do not wait for an old ACK.
    pub(super) fn connection_lost(&mut self) {
        self.pending = None;
    }

    /// Build the canonical recovery sequence from the server's current state.
    /// `Subscribe` always carries both mint scopes, so it replaces stale scopes
    /// rather than replaying mutations.
    #[must_use]
    pub(super) fn recovery(&self, actual: &SubscriptionsMessage) -> SubscriptionRecovery {
        let extra_channels = actual
            .channels
            .iter()
            .filter(|channel| !self.current.channels.contains(channel))
            .copied()
            .collect::<Vec<_>>();
        let unsubscribe = (!extra_channels.is_empty()).then(|| UnsubscribeData {
            request_id: Uuid::new_v4(),
            channels: extra_channels,
        });
        SubscriptionRecovery {
            unsubscribe,
            subscribe: self.current.shapes.map(|shapes| SubscribeData {
                shapes,
                request_id: Uuid::new_v4(),
                channels: self.current.channels.iter().copied().collect(),
                underlying_mints: self.current.underlying_mints.clone(),
                quote_mints: self.current.quote_mints.clone(),
            }),
        }
    }
}

impl SubscriptionSet {
    fn apply_subscribe(&mut self, data: &SubscribeData) {
        self.shapes = Some(data.shapes);
        self.channels.extend(data.channels.iter().copied());
        self.underlying_mints = data.underlying_mints.clone();
        self.quote_mints = data.quote_mints.clone();
    }

    fn add_mints(&mut self, data: &AddMintsData) {
        add_mints(&mut self.underlying_mints, &data.underlying_mints);
        add_mints(&mut self.quote_mints, &data.quote_mints);
    }

    fn remove_mints(&mut self, data: &RemoveMintsData) {
        remove_mints(&mut self.underlying_mints, &data.underlying_mints);
        remove_mints(&mut self.quote_mints, &data.quote_mints);
    }

    fn add_channels(&mut self, data: &AddChannelsData) {
        self.channels.extend(data.channels.iter().copied());
    }

    fn remove_channels(&mut self, channels: &[WsChannel]) {
        for channel in channels {
            self.channels.remove(channel);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ws::types::{ServerError, WsErrorCode};

    fn initial() -> SubscribeData {
        SubscribeData {
            shapes: crate::ShapeSet::ALL,
            request_id: Uuid::new_v4(),
            channels: vec![WsChannel::Rfqs],
            underlying_mints: MintScope::Only {
                mints: vec![crate::Address32::new([52; 32])],
            },
            quote_mints: MintScope::Only {
                mints: vec![crate::Address32::new([99; 32])],
            },
        }
    }

    fn actual(mints: MintScope) -> SubscriptionsMessage {
        SubscriptionsMessage {
            next_cursor: None,
            request_id: Uuid::new_v4(),
            channels: Vec::new(),
            underlying_mints: mints.clone(),
            quote_mints: mints,
        }
    }

    #[test]
    fn rejected_mutation_restores_previous_desired_target() {
        let mut desired = DesiredSubscriptions::from_initial(Some(&initial()));
        let request_id = Uuid::new_v4();
        desired.begin(&SubscriptionChange::AddChannels(AddChannelsData {
            request_id,
            channels: vec![WsChannel::Trades],
        }));
        assert!(desired.has_pending());

        desired.resolve(&ServerMessage::Reply(
            crate::ws::types::ReplyMessage::failed(
                request_id,
                ServerError::Generic {
                    code: WsErrorCode::SubscriptionScopeTooLarge,
                    message: "test".to_string(),
                },
                crate::ws::types::server::Delivery::NotApplicable,
            ),
        ));

        let recovery = desired.recovery(&actual(MintScope::All {}));
        assert!(!desired.has_pending());
        assert_eq!(
            recovery.subscribe.as_ref().unwrap().channels,
            vec![WsChannel::Rfqs]
        );
    }

    #[test]
    fn disconnect_keeps_accepted_target_for_recovery() {
        let mut desired = DesiredSubscriptions::from_initial(Some(&initial()));
        desired.begin(&SubscriptionChange::RemoveMints(RemoveMintsData {
            request_id: Uuid::new_v4(),
            underlying_mints: vec![crate::Address32::new([52; 32])],
            quote_mints: vec![crate::Address32::new([99; 32])],
        }));
        desired.connection_lost();

        let recovery = desired.recovery(&actual(MintScope::Only {
            mints: vec![crate::Address32::new([160; 32])],
        }));
        let none = MintScope::Only { mints: Vec::new() };
        let subscribe = recovery.subscribe.unwrap();
        assert_eq!(subscribe.underlying_mints, none);
        assert_eq!(subscribe.quote_mints, none);
    }

    #[test]
    fn adding_mints_to_all_keeps_all_and_removing_from_all_is_left_to_the_server() {
        let mut desired = DesiredSubscriptions::from_initial(Some(&SubscribeData {
            underlying_mints: MintScope::All {},
            quote_mints: MintScope::All {},
            ..initial()
        }));
        let mint = vec![crate::Address32::new([52; 32])];
        desired.begin(&SubscriptionChange::AddMints(AddMintsData {
            request_id: Uuid::new_v4(),
            underlying_mints: mint.clone(),
            quote_mints: mint.clone(),
        }));
        let remove = Uuid::new_v4();
        desired.begin(&SubscriptionChange::RemoveMints(RemoveMintsData {
            request_id: remove,
            underlying_mints: mint.clone(),
            quote_mints: mint,
        }));
        desired.resolve(&ServerMessage::Reply(
            crate::ws::types::ReplyMessage::failed(
                remove,
                ServerError::Generic {
                    code: WsErrorCode::MintNotInScope,
                    message: "test".to_string(),
                },
                crate::ws::types::server::Delivery::NotApplicable,
            ),
        ));
        let subscribe = desired
            .recovery(&actual(MintScope::All {}))
            .subscribe
            .unwrap();
        assert_eq!(subscribe.underlying_mints, MintScope::All {});
        assert_eq!(subscribe.quote_mints, MintScope::All {});
    }

    #[test]
    fn recovery_removes_only_extra_channels_and_replaces_mint_scopes() {
        let desired = DesiredSubscriptions::from_initial(Some(&initial()));
        let recovery = desired.recovery(&SubscriptionsMessage {
            channels: vec![WsChannel::Rfqs, WsChannel::Trades],
            ..actual(MintScope::Only {
                mints: vec![crate::Address32::new([197; 32])],
            })
        });

        let unsubscribe = recovery.unsubscribe.expect("extra channel must be removed");
        assert_eq!(unsubscribe.channels, vec![WsChannel::Trades]);
        assert_eq!(
            recovery.subscribe.as_ref().unwrap().channels,
            vec![WsChannel::Rfqs]
        );
        assert_eq!(
            recovery.subscribe.as_ref().unwrap().underlying_mints,
            MintScope::Only {
                mints: vec![crate::Address32::new([52; 32])]
            }
        );
        assert_eq!(
            recovery.subscribe.as_ref().unwrap().quote_mints,
            MintScope::Only {
                mints: vec![crate::Address32::new([99; 32])]
            }
        );
    }
}
