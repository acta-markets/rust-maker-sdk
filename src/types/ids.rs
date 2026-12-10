use std::fmt::Display;

use serde::{Deserialize, Serialize};

define_bytes32_newtype!(OrderId);

define_decimal_newtype!(
    /// Strike price, 1e9 fixed-point per one unit of the underlying
    /// ([`PRICE_SCALE`](crate::PRICE_SCALE)), independent of mint decimals.
    Strike
);
define_decimal_newtype!(
    /// Gross premium per one unit of the underlying, 1e9 fixed-point
    /// ([`PRICE_SCALE`](crate::PRICE_SCALE)), independent of mint decimals.
    Price
);
define_decimal_newtype!(
    /// Order size in the underlying mint's atomic units.
    Quantity
);

define_decimal_newtype!(Nonce);
define_numeric_newtype!(
    @base
    /// Signed atoms of a mint: positive, paid; a JSON decimal string on the wire.
    SignedAtoms, i64
);

impl Serialize for SignedAtoms {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for SignedAtoms {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        crate::wire::deserialize_decimal_i64(deserializer).map(Self)
    }
}
define_numeric_newtype!(RfqVersion, u64);
define_numeric_newtype!(OrderVersion, u64);

impl OrderVersion {
    /// Order exists and has been accepted/locked by the taker.
    pub const ACCEPTED: Self = Self::new(1);
    /// The signed transaction has been submitted for execution.
    pub const SUBMITTED: Self = Self::new(2);
    /// A final failure or expiry.
    pub const FAILED: Self = Self::new(3);
    /// An authoritative on-chain confirmation.
    pub const CONFIRMED: Self = Self::new(4);
    /// The server has no authoritative record for the requested order ID.
    pub const NOT_FOUND: Self = Self::new(0);
}
define_numeric_newtype!(Slot, u64);
define_numeric_newtype!(DurationSeconds, u64);
define_decimal_newtype!(Volume);
define_decimal_newtype!(Balance);

define_numeric_newtype!(QuoteCount, u32);
define_numeric_newtype!(TradeCount, u32);
define_numeric_newtype!(TimeoutSeconds, u32);

#[derive(
    Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub struct Decimals(pub u8);

impl Decimals {
    #[must_use]
    pub const fn new(value: u8) -> Self {
        Self(value)
    }

    #[must_use]
    pub const fn value(self) -> u8 {
        self.0
    }
}

impl Display for Decimals {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl From<u8> for Decimals {
    fn from(value: u8) -> Self {
        Self(value)
    }
}

impl From<Decimals> for u8 {
    fn from(value: Decimals) -> Self {
        value.0
    }
}

#[cfg(test)]
mod tests {
    use super::{OrderVersion, SignedAtoms};

    #[test]
    fn signed_atoms_are_canonical_decimal_strings() {
        for bad in [r#""05""#, r#""-0""#, r#""+5""#, "5", r#""""#, r#""1.5""#] {
            assert!(serde_json::from_str::<SignedAtoms>(bad).is_err(), "{bad}");
        }
        let atoms: SignedAtoms = serde_json::from_str(r#""-9223372036854775808""#).unwrap();
        assert_eq!(atoms, SignedAtoms::new(i64::MIN));
        assert_eq!(
            serde_json::to_string(&SignedAtoms::new(-6)).unwrap(),
            r#""-6""#
        );
    }

    #[test]
    fn order_version_ranks_match_wire_lifecycle_precedence() {
        assert_eq!(OrderVersion::NOT_FOUND.value(), 0);
        assert!(OrderVersion::ACCEPTED < OrderVersion::SUBMITTED);
        assert!(OrderVersion::SUBMITTED < OrderVersion::FAILED);
        assert!(OrderVersion::FAILED < OrderVersion::CONFIRMED);
    }
}

/// An address-valued identity with a cached canonical representation.
macro_rules! define_address_id {
    ($name:ident) => {
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(from = "crate::Address32", into = "crate::Address32")]
        pub struct $name {
            address: crate::Address32,
            base58: String,
        }
        impl $name {
            #[must_use]
            pub fn new(address: crate::Address32) -> Self {
                Self {
                    address,
                    base58: address.to_base58(),
                }
            }
            #[must_use]
            pub const fn address(&self) -> crate::Address32 {
                self.address
            }
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.base58
            }
        }
        impl From<crate::Address32> for $name {
            fn from(value: crate::Address32) -> Self {
                Self::new(value)
            }
        }
        impl From<$name> for crate::Address32 {
            fn from(value: $name) -> Self {
                value.address
            }
        }
        impl AsRef<str> for $name {
            fn as_ref(&self) -> &str {
                self.as_str()
            }
        }
        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.as_str())
            }
        }
        impl std::ops::Deref for $name {
            type Target = str;
            fn deref(&self) -> &Self::Target {
                self.as_str()
            }
        }
    };
}

define_address_id!(MarketId);
define_address_id!(UserId);

/// Taker direction of an indicative price request.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    Serialize,
    Deserialize,
    strum::IntoStaticStr,
    strum::EnumString,
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum TakerSide {
    Sell,
    Buy,
}

impl TakerSide {
    #[must_use]
    pub const fn is_taker_buy(self) -> bool {
        matches!(self, Self::Buy)
    }
}
/// Last applied lifecycle event in canonical chain order.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub struct PositionRevision {
    pub slot: u64,
    pub transaction_index: u32,
    pub instruction_index: u16,
}
