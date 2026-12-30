//! Derived errors in a `no_std` crate with no allocator.

#![no_std]
#![deny(warnings, missing_docs)]

use define_err::Location;
use derive_err::Error;

/// Errors from a sensor driver.
#[derive(Debug, Error)]
#[namespace("SNS")]
pub enum SensorError {
    /// The bus timed out.
    #[error("bus timed out after {0} ms")]
    #[code(1, name = TIMEOUT, help = "Check the wiring.")]
    #[category(DeadlineExceeded)]
    Timeout(u32),
    /// A formatting failure.
    #[error("format failed")]
    Format(#[from] core::fmt::Error, #[location] Location),
    /// The device said no.
    #[error(transparent)]
    Device(DeviceError),
}

/// A lower-level error.
#[derive(Debug, Error)]
#[error("device refused register {register:#04x}")]
pub struct DeviceError {
    /// The register.
    pub register: u8,
}
