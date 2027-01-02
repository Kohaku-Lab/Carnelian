//! Which helpers call others.

use crate::form::rust::Helper;

impl Helper {
    /// Whether it takes a value of any type, where others take a slice.
    pub fn takes_any(self) -> bool {
        matches!(self, Helper::Repr | Helper::Hash | Helper::HashOwn | Helper::Check)
    }

    /// The helpers that this one needs.
    pub fn needs(self) -> &'static [Helper] {
        use Helper::*;
        match self {
            SplitSpace | SplitN => &[Words],
            TextIndex => &[TextFind],
            TextRindex => &[TextRfind],
            BytesIndex => &[BytesFind],
            SliceStep | SliceSet | SliceDel | TextSliceStep => &[SliceIndices],

            KeysByLess => &[ByLess],
            ShownBigInt => &[Shown, ReprBigInt],
            ShownShared => &[Shown, ReprShared],
            ReprBigInt | Check => &[Repr],
            ParseBigInt | ParseFloat | ParseInt | ParseBase | ParseRadix => &[ParseError, Strip],
            ParseSmall => &[ParseError],
            ParseSingle => &[ParseFloat],
            Decode => &[ParseError],

            ReprBool => &[Repr, BoolText],
            ReprFloat | ReprFloat32 => &[Repr, FloatText],
            ReprBox | ReprBytes | ReprDict | ReprInt | ReprList | ReprNone | ReprOption
            | ReprSet | ReprRound | ReprShared | ReprSized | ReprStr | ReprTuple | ReprWritten => {
                &[Repr]
            }
            Shown => &[Repr, ReprInt, ReprFloat, ReprBool, ReprStr, ReprList, ReprOption],
            _ => &[],
        }
    }
}
