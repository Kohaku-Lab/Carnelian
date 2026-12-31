//! Strings as written in a program.

impl Repr for String {
    fn write(&self, out: &mut String) {
        self.as_str().write(out);
    }
}

impl Repr for str {
    fn write(&self, out: &mut String) {
        let quote = if self.contains('\'') && !self.contains('"') { '"' } else { '\'' };

        out.push(quote);
        for one in self.chars() {
            match one {
                '\n' => *out += "\\n",
                '\r' => *out += "\\r",
                '\t' => *out += "\\t",
                '\\' => *out += "\\\\",
                _ if one == quote => out.extend(['\\', one]),
                _ if is_printable(one) => out.push(one),

                '\0'..='\u{ff}' => *out += &format!("\\x{:02x}", one as u32),
                '\0'..='\u{ffff}' => *out += &format!("\\u{:04x}", one as u32),
                _ => *out += &format!("\\U{:08x}", one as u32),
            }
        }
        out.push(quote);
    }
}

/// Whether Python writes this character without an escape.
fn is_printable(one: char) -> bool {
    if one.is_ascii() {
        return !one.is_ascii_control();
    }
    let code = one as u32;
    let after = PRINTABLE.partition_point(|&(start, _)| start <= code);
    let (mut start, lengths) = PRINTABLE[after - 1];

    let mut shown = true;
    let mut length = 0;

    for &digit in lengths {
        length = length * 16 + u32::from(digit.to_ascii_uppercase() - b'A');
        if digit.is_ascii_uppercase() {
            start += length;
            if code < start {
                return shown;
            }
            shown = !shown;
            length = 0;
        }
    }
    shown
}

/// Python 3.13 printable runs (Unicode 15.1.0), from scripts/printable.py.
const PRINTABLE: &[(u32, &[u8])] = &[
    (32, b"fPcCMBcmKCGEHBBBbEBbiNBcGCdCCDBdHIbLEGbBbGBmA"),
    (1758, b"dACdLCgFOdLCdBCPBbMCBBLFbPJeKBkBBICCCbGBH"),
    (2482, b"BDECJCCCEIBECBFCbJCDBGECCbGBHBCBC"),
    (2616, b"CCBBFECCDDBHEBBHbBKDBJBDBbGBHBCBF"),
    (2748, b"KBDBDCBPECMHHBDBICCCbGBHBCBFCJCC"),
    (2891, b"DHDECBFCbCKCBGDDBEDCBBBCDCDDDMEF"),
    (3014, b"DBECBGBObFFNBDBbHBbACJBDBEHCBDCBCE"),
    (3174, b"KHbGBDBbHBKBFCJBDBEHCGCBECKBDMNBD"),
    (3346, b"dDBDBGEbACbKBDBbCDbIBJBBCHDBEGBBBIGK"),
    (3570, b"DMdKEbNcFCBBBFBbIBBBbHCFBBBHBKCEcAeIBcE"),
    (3953, b"cHBcEBPBNcFmGBBFBCbhJBECHBBBECcJBECcBBE"),
    (4792, b"HBBBECPBdJBECeDCcADbKGfGCGCciABbMDfJHbGJbI"),
    (5952, b"bEMNBDBCMfOCKGKGOBLGfJHcLFeGKbPBMEMEB"),
    (6468, b"cKCFLcMEbKGLDdOCeBBbNCLGKGOCbPdBeNDcPBhEIdM"),
    (7227, b"PDdMHcLCLIcLFcbGCGCcGCGCIBBBBBBBbPCdFBP"),
    (8134, b"OCGBbDCDBJbBbIIcPbBCCbLBNDcBPcBPiMEcjHbJLbFhbE"),
    (11126, b"cABbfNFcNBBFBCdIHCObIJHBHBHBHBHBHBHBH"),
    (11744, b"hOcCbKBfJMnGbKbABdPBfGCgHFcLBfOBfELdABhcgNDdHJbfMbElI"),
    (42752, b"mLFCBBBFbIdLDKGdIIeGIMGhELbODeOBLEcBBdHJO"),
    (43600, b"KCgHbIbMKGCGCGJHBHBdMEhOCKGclkEMbHEdBcbaEbgOCgK"),
    (64256, b"HMFFbKBFBBBCBCBhNbAblNCdGHBcAcKGdDBbDBEEF"),
    (65142, b"iHElODGCGCGCDDHBHNCCMBbKBbDBCBPCOcChL"),
    (65792, b"DEcNDfIBNDBcPcOiCbNDdBPbMEcEJbOFcLFbOBcFEOcKjO"),
    (66720, b"KGcEEcEEcIIdELMBPBHBCBLBPBHBCeDbdHJbGKI"),
    (67456, b"GBcKBJeFGCBBcMBCDBCbHBeIIJdAbDBCFcBDbLFB"),
    (67968, b"dIEbECdCBCFIBDBbNCDEKHJHeAcAcHEMJdGDbNCbL"),
    (68472, b"bKHEMHfAeJdHdDNdDHcOIKbcGbPBcKBDCCeLcLIcKbGbKcGbM"),
    (69600, b"bHJeOEcEJdOBFNbJHKGdFBbCIcHJgABbELbCBcPdOHBB"),
    (70282, b"EBPBLGdLFKGEBICCCbGBHBCBFBKCCCDCB"),
    (70487, b"BFHCHDFiLfMBFbOeIIKkGdGCcGcCeFLKGNbDdKGKdGbL"),
    (71453, b"PEbHlJdMgEfDMICBCIBCBbOBCCMJKeGICcOCLbLeI"),
    (72272, b"fDNeJHKpGJBcNBOKbNDcACbGBOeJHBCBcMDBBCBJ"),
    (73040, b"KGGBCBcFBCBGHKbdGbJHbBBcJDbMfGBPdCNdjLgGgPBF"),
    (74880, b"mEkeMgDNedAbAbGpkKceHcblJcdJHbPBKEfBBKGbOCGKeGKKBHBbF"),
    (93053, b"bDclAfLgFeLEdJHbBeAFLCObhpIIenGcKJccoHEBHBCBbcDPBbND"),
    (110933, b"BOEIbiMjaEgLFNDJHKCEbcgAcOCbHJhEdMpGKcHCeKIhAbFeG"),
    (119488, b"bEMbEMfHJbJiHfFBeHBCCBCCCEBMBBBHBeBBECI"),
    (120086, b"HBbMBEBFBBDHBbfECbcECclOPFBPefAbPGGnFHBbBCH"),
    (122915, b"CBFFdOcBBhAcNDOCKECbeAbPbBdKFBbnAcKcoGHBEBCBP"),
    (124928, b"mFCbAcJeMEKECdbBeEeMdNmCEBbLBCBBCBBKBEBBBB"),
    (126530, b"BEBBBBBBDBCBBCBBBBBBBBBBCBBCEBH"),
    (126580, b"EBEBBBKBbBFDBFBbBdECbaOcMEgEMPCPBPBcFKkO"),
    (127462, b"bNNcMEJHCOGjKdnIEbBDNDhHEfPGMEBPMEdIIKGcI"),
    (129168, b"bOCCeObfEMOCNDJHcOBHIOEJHJHjDBdHcFKeaGkgoAcAbadK"),
    (177984, b"nOCbgiCObndBPcgOjkCcbOfoCbdeLFbagAknnfApA"),
];
