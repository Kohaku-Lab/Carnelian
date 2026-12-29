//! Fixed-size digests from RustCrypto.

use digest::Digest;

/// Exposes a one-shot function for each named RustCrypto digest.
macro_rules! digests {
    ($($name:ident => $ty:path,)*) => {$(
        /// Returns the raw digest of `data`.
        pub fn $name(data: &[u8]) -> Vec<u8> {
            <$ty>::digest(data).to_vec()
        }
    )*};
}

digests! {
    ascon_hash256 => ascon_hash256::AsconHash256,
    bash_hash256 => bash_hash::BashHash256,
    bash_hash384 => bash_hash::BashHash384,
    bash_hash512 => bash_hash::BashHash512,
    belt_hash => belt_hash::BeltHash,
    blake2b128 => blake2::Blake2b128,
    blake2b256 => blake2::Blake2b256,
    blake2b512 => blake2::Blake2b512,
    blake2s128 => blake2::Blake2s128,
    blake2s256 => blake2::Blake2s256,

    fsb160 => fsb::Fsb160,
    fsb224 => fsb::Fsb224,
    fsb256 => fsb::Fsb256,
    fsb384 => fsb::Fsb384,
    fsb512 => fsb::Fsb512,
    gost94_crypto_pro => gost94::Gost94CryptoPro,
    gost94_s2015 => gost94::Gost94s2015,
    gost94_test => gost94::Gost94Test,
    gost94_ua => gost94::Gost94UA,

    groestl224 => groestl::Groestl224,
    groestl256 => groestl::Groestl256,
    groestl384 => groestl::Groestl384,
    groestl512 => groestl::Groestl512,
    jh224 => jh::Jh224,
    jh256 => jh::Jh256,
    jh384 => jh::Jh384,
    jh512 => jh::Jh512,
    keccak224 => sha3::Keccak224,
    keccak256 => sha3::Keccak256,
    keccak384 => sha3::Keccak384,
    keccak512 => sha3::Keccak512,
    keccak256_full => sha3::Keccak256Full,
    kupyna224 => kupyna::Kupyna224,
    kupyna256 => kupyna::Kupyna256,
    kupyna384 => kupyna::Kupyna384,
    kupyna512 => kupyna::Kupyna512,

    md2 => md2::Md2,
    md4 => md4::Md4,
    md5 => md5::Md5,
    ripemd128 => ripemd::Ripemd128,
    ripemd160 => ripemd::Ripemd160,
    ripemd256 => ripemd::Ripemd256,
    ripemd320 => ripemd::Ripemd320,

    sha1 => sha1::Sha1,
    sha224 => sha2::Sha224,
    sha256 => sha2::Sha256,
    sha384 => sha2::Sha384,
    sha512 => sha2::Sha512,
    sha512_224 => sha2::Sha512_224,
    sha512_256 => sha2::Sha512_256,
    sha3_224 => sha3::Sha3_224,
    sha3_256 => sha3::Sha3_256,
    sha3_384 => sha3::Sha3_384,
    sha3_512 => sha3::Sha3_512,

    shabal192 => shabal::Shabal192,
    shabal224 => shabal::Shabal224,
    shabal256 => shabal::Shabal256,
    shabal384 => shabal::Shabal384,
    shabal512 => shabal::Shabal512,
    skein256_256 => skein::Skein256_256,
    skein256_512 => skein::Skein256_512,
    skein512_256 => skein::Skein512_256,
    skein512_512 => skein::Skein512_512,
    skein1024_256 => skein::Skein1024_256,
    skein1024_512 => skein::Skein1024_512,
    skein1024_1024 => skein::Skein1024_1024,

    sm3 => sm3::Sm3,
    streebog256 => streebog::Streebog256,
    streebog512 => streebog::Streebog512,
    tiger => tiger::Tiger,
    tiger2 => tiger::Tiger2,
    whirlpool => whirlpool::Whirlpool,
}

/// Returns the SHA-1 digest only when the collision detector accepts the input.
pub fn sha1_checked(data: &[u8]) -> Option<Vec<u8>> {
    accepted_sha1(&sha1_checked::Sha1::try_digest(data))
}

/// Rejects both flagged outcomes, including a digest changed by the detector.
pub(super) fn accepted_sha1(result: &sha1_checked::CollisionResult) -> Option<Vec<u8>> {
    (!result.has_collision()).then(|| result.hash().to_vec())
}
