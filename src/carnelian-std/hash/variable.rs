//! Hashes whose output length is part of the input to the algorithm.

use digest::block_api::{Buffer, TruncSide, VariableOutputCore};
use digest::{consts, Digest, Output};

/// Runs a RustCrypto variable-output digest with its requested size and truncation rule.
fn digest<D: VariableOutputCore>(data: &[u8], size: i64) -> Vec<u8> {
    let Ok(size) = usize::try_from(size) else {
        panic!("digest size must be a positive byte count");
    };
    assert!(size > 0, "digest size must be positive");
    let Ok(mut state) = D::new(size) else {
        panic!("digest size exceeds the maximum for this hash");
    };
    let mut buffer = Buffer::<D>::default();
    buffer.digest_blocks(data, |blocks| state.update_blocks(blocks));

    let mut output = Output::<D>::default();
    state.finalize_variable_core(&mut buffer, &mut output);
    match D::TRUNC_SIDE {
        TruncSide::Left => output[..size].to_vec(),
        TruncSide::Right => output[output.len() - size..].to_vec(),
    }
}

/// BLAKE2b with a digest of 1 to 64 bytes.
pub fn blake2b(data: &[u8], size: i64) -> Vec<u8> {
    digest::<blake2::Blake2bVarCore>(data, size)
}

/// BLAKE2s with a digest of 1 to 32 bytes.
pub fn blake2s(data: &[u8], size: i64) -> Vec<u8> {
    digest::<blake2::Blake2sVarCore>(data, size)
}

/// Grøstl with a digest of 1 to 64 bytes.
pub fn groestl(data: &[u8], size: i64) -> Vec<u8> {
    use groestl::block_api::{GroestlLongVarCore, GroestlShortVarCore};

    match size {
        ..=32 => digest::<GroestlShortVarCore>(data, size),
        _ => digest::<GroestlLongVarCore>(data, size),
    }
}

/// Kupyna with a digest of 1 to 64 bytes.
pub fn kupyna(data: &[u8], size: i64) -> Vec<u8> {
    use kupyna::block_api::{KupynaLongVarCore, KupynaShortVarCore};

    match size {
        ..=32 => digest::<KupynaShortVarCore>(data, size),
        _ => digest::<KupynaLongVarCore>(data, size),
    }
}

/// Bash with any of its sixteen output sizes.
pub fn bash_hash(data: &[u8], size: i64) -> Vec<u8> {
    macro_rules! sizes {
        ($($ty:ident),*) => {
            match size {
                $(consts::$ty::I64 => bash_hash::BashHash::<consts::$ty>::digest(data).to_vec(),)*
                _ => panic!("Bash digest size must be a multiple of 4 from 4 to 64"),
            }
        };
    }

    use digest::typenum::Unsigned;
    sizes!(U4, U8, U12, U16, U20, U24, U28, U32, U36, U40, U44, U48, U52, U56, U60, U64)
}
