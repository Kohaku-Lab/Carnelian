//! What an object of any kind of a class answers: whether it is equal, how it is written, and a copy.

use crate::backend::rust::declarations::classes::family::HANDLE;
use crate::backend::rust::text::Rust;
use crate::form::rust::{Family, Struct};

/// How two handles are compared. The object decides, whichever class its handle names.
pub(super) fn equality(out: &mut Rust, one: &Struct, family: &Family) {
    let handle = &family.handle;
    let top = one.families.last().map_or(handle, |top| &top.handle);
    if !one.auto_eq && !one.abilities.says_equal {
        return;
    }

    let mut text = format!(
        "
impl {handle} {{
    /// What `==` gives. If one is of a class below that of the other, it is asked first.
    pub fn __crn_equal<T: Clone + Into<{top}>>(&self, other: &T) -> bool {{
        let (me, other): ({top}, {top}) = (self.clone().into(), other.clone().into());
        let is_turned = me.__crn_counted().__crn_is_above(&other);
        let (one, two) = if is_turned {{ (other, me) }} else {{ (me, other) }};
        one.__crn_counted().__crn_same(&two)
    }}
}}

impl PartialEq for {handle} {{
    /// An object is equal to itself.
    fn eq(&self, other: &Self) -> bool {{
        {HANDLE}::place(&self.0) == {HANDLE}::place(&other.0) || self.__crn_equal(other)
    }}
}}

"
    );
    if !one.abilities.says_hash {
        text += &format!("\nimpl Eq for {handle} {{}}\n");
    }
    out.line(0, &text, Some(one.span));
}

/// How two are compared that may stand anywhere. One without a handle is of the very class.
pub(super) fn compared_at(out: &mut Rust, one: &Struct, family: &Family) {
    let (handle, data, exact) = (&family.handle, &family.data, &one.exact);
    let at = format!("&dyn carnelian_std::own::At<{data}>");
    let alone = match (one.abilities.says_equal, family.compares_anywhere) {
        (true, false) => return,
        (true, true) => format!(
            "            (Some(a), None) => a.equals(other),
            (None, Some(b)) if !b.__crn_is::<{exact}>() => b.equals(one),
            _ => {data}::equals(one, other),"
        ),
        (false, _) if one.auto_eq => format!(
            "            (Some(a), None) if !a.__crn_is::<{exact}>() => false,
            (None, Some(b)) if !b.__crn_is::<{exact}>() => false,
            _ => *one.borrow() == *other.borrow(),"
        ),
        (false, _) => return,
    };
    let text = format!(
        "\
#[allow(dead_code)]
impl {handle} {{
    /// What `==` gives for two of the class or of one below it, wherever they stand.
    pub fn __crn_same_at(one: {at}, other: {at}) -> bool {{
        match (Self::__crn_at(one), Self::__crn_at(other)) {{
            (Some(a), Some(b)) => a == b,
{alone}
        }}
    }}
}}
"
    );
    out.line(0, &text, Some(one.span));
}

/// How the handle is written as JSON and as a row of a table.
pub(super) fn recorded(out: &mut Rust, one: &Struct, family: &Family) {
    let handle = &family.handle;
    if one.record.to_json {
        let text = format!(
            "\
impl carnelian_std::ToJson for {handle} {{
    fn to_json(&self, out: &mut carnelian_std::JsonWriter) {{ self.__crn_counted().__crn_json(out); }}
}}
"
        );
        out.line(0, &text, Some(one.span));
    }

    if one.record.to_csv {
        let exact = &one.exact;
        let text = format!(
            "\
impl carnelian_std::ToCsv for {handle} {{
    const HEADER: &'static [&'static str] = <{exact} as carnelian_std::ToCsv>::HEADER;
    fn to_csv(&self, out: &mut carnelian_std::CsvWriter) {{
        self.__crn_counted().__crn_csv(Self::HEADER, out);
    }}
}}
"
        );
        out.line(0, &text, Some(one.span));
    }
}

/// The copy of whatever class the object is.
pub(super) fn copied(out: &mut Rust, one: &Struct, family: &Family) {
    let handle = &family.handle;
    let found = match family.is_top {
        true => "self.__crn_counted().__crn_apart(copies)".to_owned(),
        false => {
            "self.__crn_counted().__crn_apart(copies).__crn_kind().expect(\"a copy is of the same class\")"
                .to_owned()
        }
    };
    let text = format!(
        "\
impl carnelian_std::Apart for {handle} {{
    /// What is below may lead back to this.
    const GOES_ROUND: bool = true;

    fn apart_in(&self, copies: &mut carnelian_std::Copies) -> Self {{ {found} }}
}}
"
    );
    out.line(0, &text, Some(one.span));
}
