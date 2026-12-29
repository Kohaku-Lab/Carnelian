//! What the bytes are. The two sums are those of the version that Karyo has, which is written in Rust by hand.

use super::{Packer, Reader};

const BEGIN: u64 = 0xcbf2_9ce4_8422_2325;

/// Adds bytes to a sum (FNV-1a).
fn sum(all: &[u8], before: u64) -> u64 {
    let add = |sum: u64, byte: &u8| (sum ^ u64::from(*byte)).wrapping_mul(0x100_0000_01b3);
    all.iter().fold(before, add)
}

/// The bytes that `write` makes.
fn packed(write: impl Fn(&mut Packer<'_>)) -> Vec<u8> {
    let mut out = Vec::new();
    write(&mut Packer(&mut out));
    out
}

/// Every form of every value, at and beside the places where the form changes.
fn values() -> Vec<Vec<u8>> {
    let mut all =
        vec![packed(|to| to.nil()), packed(|to| to.bool(true)), packed(|to| to.bool(false))];

    for bit in 0..64 {
        for near in [-1_i64, 0, 1] {
            let number = (1_u64 << bit).wrapping_add(near as u64);
            all.push(packed(|to| to.uint(number)));
            all.push(packed(|to| to.int(number as i64)));
            all.push(packed(|to| to.int((number as i64).wrapping_neg())));
            all.push(packed(|to| to.float(number as f64)));
            all.push(packed(|to| to.float(-1.0 / (number as f64 + 0.5))));
        }
    }

    for number in [f64::NAN, f64::INFINITY, -0.0, f64::MIN_POSITIVE] {
        all.push(packed(|to| to.float(number)));
    }
    for size in [0, 1, 15, 16, 17, 31, 32, 33, 255, 256, 257, 65535, 65536, 70000] {
        all.push(packed(|to| to.str(&"é".repeat(size / 2))));
        all.push(packed(|to| to.str(&"x".repeat(size))));
        all.push(packed(|to| to.bin(&vec![7; size])));
        all.push(packed(|to| to.list(size)));
        all.push(packed(|to| to.map(size)));
    }
    all
}

/// What each way to read says of these bytes, and how many are left where it found something.
fn read(from: &[u8]) -> String {
    let mut one = Reader(from);
    let any = one.any();
    let first = format!("{any:?} {:?};", any.map(|_| one.0.len()));

    let mut one = Reader(from);
    let number = one.uint();
    let second = format!("{number:?} {:?};", number.map(|_| one.0.len()));

    let whole = format!("{:?};", Reader(from).value());
    let (flag, text) = (Reader(from).bool(), Reader(from).str());
    let (list, map) = (Reader(from).list(), Reader(from).map());
    format!("{first}{second}{whole}{flag:?} {text:?} {list:?} {map:?}")
}

#[test]
fn numbers_and_lengths_have_the_shortest_form() {
    // Those of the description of MessagePack.
    assert_eq!(packed(|to| to.uint(127)), [0x7f]);
    assert_eq!(packed(|to| to.uint(128)), [0xcc, 0x80]);
    assert_eq!(packed(|to| to.uint(u64::MAX)), [0xcf, 255, 255, 255, 255, 255, 255, 255, 255]);
    assert_eq!(packed(|to| to.int(-32)), [0xe0]);
    assert_eq!(packed(|to| to.int(-33)), [0xd0, 0xdf]);

    assert_eq!(packed(|to| to.float(1.5)), [0xcb, 0x3f, 0xf8, 0, 0, 0, 0, 0, 0]);
    assert_eq!(packed(|to| to.str("né")), [0xa3, b'n', 0xc3, 0xa9]);
    assert_eq!(packed(|to| to.list(16)), [0xdc, 0, 16]);
    assert_eq!(packed(|to| to.map(3)), [0x83]);
}

#[test]
fn every_value_has_the_bytes_that_it_has_in_a_file_of_karyo() {
    let all = values();
    assert_eq!(all.len(), 1037);
    assert_eq!(all.iter().fold(BEGIN, |before, one| sum(one, before)), 0x3899_fbfd_3eb8_853b);
}

#[test]
fn whole_and_damaged_bytes_are_read_as_karyo_reads_them() {
    let mut said = BEGIN;
    let mut look = |from: &[u8]| said = sum(read(from).as_bytes(), said);

    for one in values() {
        look(&one);
        (0..one.len().min(12)).for_each(|end| look(&one[..end]));
        look(&one[..one.len() - 1]);
    }

    // Every first byte, with something behind it that is the same each time.
    let mut state = 7_u64;
    for first in 0..=255_u8 {
        for length in 0..24 {
            let mut one = vec![first];
            for _ in 0..length {
                state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                one.push((state >> 56) as u8 & if length % 2 == 0 { 0xff } else { 0x0f });
            }
            look(&one);
        }
    }
    assert_eq!(said, 0xfdf3_d6bc_93d7_2f72);
}
