//! Extendable-output functions with lengths in bytes.

use digest::{ExtendableOutput, TryCustomizedInit};

/// Allocates the requested output, rejecting invalid lengths before a hash is computed.
fn output(length: i64) -> Vec<u8> {
    let Ok(length) = usize::try_from(length) else {
        panic!("hash length must fit in a non-negative byte count");
    };
    let mut bytes = Vec::new();
    assert!(bytes.try_reserve_exact(length).is_ok(), "hash output is too large");
    bytes.resize(length, 0);
    bytes
}

/// Reads the requested bytes from a RustCrypto extendable-output function.
fn read(mut state: impl ExtendableOutput, data: &[u8], length: i64) -> Vec<u8> {
    let mut bytes = output(length);
    state.update(data);
    state.finalize_xof_into(&mut bytes);
    bytes
}

/// Ascon-XOF128.
pub fn ascon_xof128(data: &[u8], length: i64) -> Vec<u8> {
    read(ascon_xof128::AsconXof128::default(), data, length)
}

/// Ascon-CXOF128 with up to 256 bytes of customization.
pub fn ascon_cxof128(data: &[u8], length: i64, custom: &[u8]) -> Vec<u8> {
    let Ok(state) = ascon_xof128::AsconCxof128::try_new_customized(custom) else {
        panic!("Ascon customization must be at most 256 bytes");
    };
    read(state, data, length)
}

/// Bash-PRG-Hash with a header of up to fifteen four-byte words.
pub fn bash_prg_hash(
    data: &[u8],
    length: i64,
    level: i64,
    capacity: i64,
    header: &[u8],
) -> Vec<u8> {
    use bash_prg_hash::*;

    /// Applies the selected variant with its header.
    fn run<D: TryCustomizedInit + ExtendableOutput>(
        data: &[u8],
        length: i64,
        header: &[u8],
    ) -> Vec<u8> {
        let Ok(state) = D::try_new_customized(header) else {
            panic!("Bash header length must be a multiple of 4 up to 60 bytes");
        };
        read(state, data, length)
    }

    match (level, capacity) {
        (128, 1) => run::<BashPrgHash1281>(data, length, header),
        (128, 2) => run::<BashPrgHash1282>(data, length, header),
        (192, 1) => run::<BashPrgHash1921>(data, length, header),
        (192, 2) => run::<BashPrgHash1922>(data, length, header),
        (256, 1) => run::<BashPrgHash2561>(data, length, header),
        (256, 2) => run::<BashPrgHash2562>(data, length, header),
        _ => panic!("Bash level must be 128, 192 or 256 and capacity must be 1 or 2"),
    }
}

/// The requested bytes of BLAKE3 output.
pub fn blake3(data: &[u8], length: i64) -> Vec<u8> {
    let mut bytes = output(length);
    blake3::Hasher::new().update(data).finalize_xof().fill(&mut bytes);
    bytes
}

/// SHAKE128.
pub fn shake_128(data: &[u8], length: i64) -> Vec<u8> {
    read(shake::Shake128::default(), data, length)
}

/// SHAKE256.
pub fn shake_256(data: &[u8], length: i64) -> Vec<u8> {
    read(shake::Shake256::default(), data, length)
}

/// cSHAKE128 with a customization string and a function name.
pub fn cshake_128(data: &[u8], length: i64, custom: &[u8], name: &[u8]) -> Vec<u8> {
    read(cshake::CShake128::new_with_function_name(name, custom), data, length)
}

/// cSHAKE256 with a customization string and a function name.
pub fn cshake_256(data: &[u8], length: i64, custom: &[u8], name: &[u8]) -> Vec<u8> {
    read(cshake::CShake256::new_with_function_name(name, custom), data, length)
}

/// KangarooTwelve with a 128-bit security level.
pub fn kt128(data: &[u8], length: i64, custom: &[u8]) -> Vec<u8> {
    read(k12::CustomRefKt128::new_customized(custom), data, length)
}

/// KangarooTwelve with a 256-bit security level.
pub fn kt256(data: &[u8], length: i64, custom: &[u8]) -> Vec<u8> {
    read(k12::CustomRefKt256::new_customized(custom), data, length)
}

/// TurboSHAKE128 with a domain separator.
pub fn turboshake_128(data: &[u8], length: i64, domain: i64) -> Vec<u8> {
    turbo::<168>(data, length, domain)
}

/// TurboSHAKE256 with a domain separator.
pub fn turboshake_256(data: &[u8], length: i64, domain: i64) -> Vec<u8> {
    turbo::<136>(data, length, domain)
}

/// Selects the RustCrypto type for a seven-bit domain separator.
fn turbo<const RATE: usize>(data: &[u8], length: i64, domain: i64) -> Vec<u8> {
    macro_rules! domains {
        ($($d:literal),*) => {
            match domain {
                $($d => read(turboshake::TurboShake::<RATE, $d>::default(), data, length),)*
                _ => panic!("TurboSHAKE domain must be between 1 and 127"),
            }
        };
    }

    domains!(
        1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25,
        26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48,
        49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69, 70, 71,
        72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85, 86, 87, 88, 89, 90, 91, 92, 93, 94,
        95, 96, 97, 98, 99, 100, 101, 102, 103, 104, 105, 106, 107, 108, 109, 110, 111, 112, 113,
        114, 115, 116, 117, 118, 119, 120, 121, 122, 123, 124, 125, 126, 127
    )
}
