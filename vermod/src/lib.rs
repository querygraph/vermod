//! Types used by generated Vermod modules. The checker is a build dependency.
#![forbid(unsafe_code)]

pub use num_bigint::BigUint as Nat;
use std::str::FromStr;

#[doc(hidden)]
pub mod codec;
#[doc(hidden)]
pub mod runtime;

/// Nonnegative integer with the range of the chosen OxCaml target.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MachineNat<const MAX: u64 = 4611686018427387903>(u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidNat;
impl std::fmt::Display for InvalidNat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("expected a canonical unsigned integer in range")
    }
}
impl std::error::Error for InvalidNat {}

impl<const MAX: u64> MachineNat<MAX> {
    pub const MAX: u64 = MAX;
    pub fn new(n: u64) -> Result<Self, InvalidNat> {
        if n <= MAX {
            Ok(Self(n))
        } else {
            Err(InvalidNat)
        }
    }
    pub fn get(self) -> u64 {
        self.0
    }
}

impl<const MAX: u64> FromStr for MachineNat<MAX> {
    type Err = InvalidNat;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        decimal(s)?;
        Self::new(s.parse().map_err(|_| InvalidNat)?)
    }
}

fn decimal(s: &str) -> Result<(), InvalidNat> {
    if s.is_empty() || (s.starts_with('0') && s.len() > 1) || !s.bytes().all(|b| b.is_ascii_digit())
    {
        Err(InvalidNat)
    } else {
        Ok(())
    }
}

/// Parse the canonical decimal wire representation without floating point.
pub fn parse_nat(s: &str) -> Result<Nat, InvalidNat> {
    decimal(s)?;
    let n: Nat = s.parse().map_err(|_| InvalidNat)?;
    if n.bits() > runtime::MAX_BITS {
        return Err(InvalidNat);
    }
    Ok(n)
}
