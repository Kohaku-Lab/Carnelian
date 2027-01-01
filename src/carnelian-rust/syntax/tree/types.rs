//! Types as they were written.

use crate::syntax::tree::Name;

/// How a type is written.
#[derive(Clone, Debug)]
pub enum TypeForm {
    /// `list[int]`
    Named,
    /// `any Shape`
    Any,
    /// `int | str`
    Union,
    /// `(int, str) -> bool`, whose parameters are the types in the brackets. It is `grouped` in
    /// brackets of its own.
    Function {
        gives: Option<Box<TypeName>>,
        raises: Vec<Name>,
        grouped: bool,
        mutable: Box<[bool]>,
        says_none: bool,
    },
    /// `Iterator[int]`, or with `yields` what stands behind `-> yield`. It is `grouped` as above.
    Iteration { yields: bool, raises: Vec<Name>, grouped: bool },
    /// Nothing at all, where it can be found out.
    LeftOut,
}

/// A type as it was written, such as `list[int]`.
#[derive(Clone, Debug)]
pub struct TypeName {
    pub form: TypeForm,
    pub name: Name,
    /// The types in its brackets.
    pub args: Vec<TypeName>,
    /// Whether `| None` stands behind it.
    pub or_none: bool,
    pub is_view: bool,
    pub is_own: bool,
}

impl TypeName {
    /// Whether it says what a function gives one after the other.
    pub fn yields(&self) -> bool {
        matches!(self.form, TypeForm::Iteration { yields: true, .. })
    }
}
