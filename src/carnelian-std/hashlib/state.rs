//! The running state of a hash and the checksum of a byte sequence.

use digest::{ExtendableOutput, Update};
use std::fmt;

use super::fixed::Fixed;
use super::variable::Variable;

/// The algorithms available to a Carnelian hash object.
#[derive(Clone)]
enum Algorithm {
    Fixed(Fixed),
    Blake2b(Variable<blake2::Blake2bVarCore>),
    Blake2s(Variable<blake2::Blake2sVarCore>),
    Blake3(Box<blake3::Hasher>, i64),
    Shake128(shake::Shake128),
    Shake256(shake::Shake256),
}

/// A hash in progress, independent of all its copies.
#[derive(Clone)]
pub struct State(Algorithm);

impl fmt::Debug for State {
    /// Identifies a hash without disclosing its contents.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("State")
    }
}

impl State {
    /// Starts the chosen algorithm, optionally with an HMAC key.
    pub fn new(name: &str, size: Option<i64>, key: Option<&[u8]>) -> Self {
        let state = match (name, size, key) {
            ("blake2b", Some(size), None) => Algorithm::Blake2b(Variable::new(size)),
            ("blake2s", Some(size), None) => Algorithm::Blake2s(Variable::new(size)),
            ("blake3", size, None) => Algorithm::Blake3(Box::default(), size.unwrap_or(32)),
            ("shake_128", None, None) => Algorithm::Shake128(shake::Shake128::default()),
            ("shake_256", None, None) => Algorithm::Shake256(shake::Shake256::default()),
            (_, None, _) => Algorithm::Fixed(Fixed::new(name, key)),
            _ => panic!("unexpected digest size for {name}"),
        };

        Self(state)
    }

    /// Number of output bytes, or zero for SHAKE.
    pub fn size(&self) -> i64 {
        match &self.0 {
            Algorithm::Fixed(h) => h.size() as i64,
            Algorithm::Blake2b(h) => h.size as i64,
            Algorithm::Blake2s(h) => h.size as i64,
            Algorithm::Blake3(_, size) => *size,
            Algorithm::Shake128(_) | Algorithm::Shake256(_) => 0,
        }
    }

    /// Adds the next bytes to the hash.
    pub fn update(&mut self, data: &[u8]) {
        match &mut self.0 {
            Algorithm::Fixed(h) => h.update(data),
            Algorithm::Blake2b(h) => h.update(data),
            Algorithm::Blake2s(h) => h.update(data),
            Algorithm::Blake3(h, _) => {
                h.update(data);
            }
            Algorithm::Shake128(h) => h.update(data),
            Algorithm::Shake256(h) => h.update(data),
        }
    }

    /// The digest so far, or nothing if the requested output does not fit.
    pub fn digest(&self, length: i64) -> Option<Vec<u8>> {
        let bytes = match &self.0 {
            Algorithm::Fixed(h) => h.digest(),
            Algorithm::Blake2b(h) => h.clone().digest(),
            Algorithm::Blake2s(h) => h.clone().digest(),
            Algorithm::Blake3(h, size) => {
                let mut bytes = output(*size)?;
                h.finalize_xof().fill(&mut bytes);
                bytes
            }
            Algorithm::Shake128(h) => read(h.clone(), length)?,
            Algorithm::Shake256(h) => read(h.clone(), length)?,
        };

        Some(bytes)
    }
}

/// The requested bytes of extendable output.
fn read(state: impl ExtendableOutput, length: i64) -> Option<Vec<u8>> {
    let mut bytes = output(length)?;
    state.finalize_xof_into(&mut bytes);
    Some(bytes)
}

/// Allocates space for the output.
fn output(length: i64) -> Option<Vec<u8>> {
    let length = usize::try_from(length).ok()?;
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(length).ok()?;

    bytes.resize(length, 0);
    Some(bytes)
}

/// The unsigned CRC-32 checksum, starting with the given value.
pub fn crc32(data: &[u8], value: i64) -> i64 {
    let mut crc = crc32fast::Hasher::new_with_initial(value as u32);
    crc.update(data);
    i64::from(crc.finalize())
}
