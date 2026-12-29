//! Fixed-size RustCrypto digests and their HMACs.

use digest::{FixedOutput, KeyInit, OutputSizeUser, Update};
use hmac::SimpleHmac;

/// Pairs each algorithm with the HMAC that uses it.
macro_rules! digests {
    ($($name:literal => $plain:ident, $mac:ident: $ty:path,)*) => {
        /// A fixed-size hash or message authentication code in progress.
        #[derive(Clone)]
        pub(super) enum Fixed {
            $($plain($ty), $mac(SimpleHmac<$ty>),)*
        }

        impl Fixed {
            /// Starts a hash without a key or an HMAC with one, including an empty key.
            pub fn new(name: &str, key: Option<&[u8]>) -> Self {
                match name {
                    $($name => match key {
                        None => Self::$plain(<$ty>::default()),
                        Some(key) => Self::$mac(SimpleHmac::new_from_slice(key).expect("HMAC accepts any key")),
                    },)*
                    _ => panic!("unknown digest: {name}"),
                }
            }

            /// The byte count of the digest.
            pub fn size(&self) -> usize {
                match self {
                    $(Self::$plain(_) | Self::$mac(_) => <$ty>::output_size(),)*
                }
            }

            /// Adds bytes to the message.
            pub fn update(&mut self, data: &[u8]) {
                match self {
                    $(Self::$plain(h) => h.update(data), Self::$mac(h) => h.update(data),)*
                }
            }

            /// The result at this point in the message.
            pub fn digest(&self) -> Vec<u8> {
                match self {
                    $(Self::$plain(h) => h.clone().finalize_fixed().to_vec(),
                      Self::$mac(h) => h.clone().finalize_fixed().to_vec(),)*
                }
            }
        }
    };
}

digests! {
    "md5" => Md5, HmacMd5: md5::Md5,
    "sha1" => Sha1, HmacSha1: sha1::Sha1,
    "sha224" => Sha224, HmacSha224: sha2::Sha224,
    "sha256" => Sha256, HmacSha256: sha2::Sha256,
    "sha384" => Sha384, HmacSha384: sha2::Sha384,
    "sha512" => Sha512, HmacSha512: sha2::Sha512,
    "sha3_224" => Sha3_224, HmacSha3_224: sha3::Sha3_224,
    "sha3_256" => Sha3_256, HmacSha3_256: sha3::Sha3_256,
    "sha3_384" => Sha3_384, HmacSha3_384: sha3::Sha3_384,
    "sha3_512" => Sha3_512, HmacSha3_512: sha3::Sha3_512,
    "blake2b" => Blake2b, HmacBlake2b: blake2::Blake2b512,
    "blake2s" => Blake2s, HmacBlake2s: blake2::Blake2s256,
}
