//! SQLite storage classes and their conversions to Carnelian scalars.

use std::rc::Rc;

use super::{Value, ValueRef};

/// A value bound to one SQLite parameter, never part of the SQL text.
pub trait SqlValue: std::fmt::Debug + 'static {
    /// Its SQLite storage representation.
    fn bind(&self) -> Value;
}

impl crate::ApartRc for dyn SqlValue {
    /// SQL scalars have no mutable state.
    fn apart_rc(this: &Rc<Self>, _: &mut crate::Copies) -> Rc<Self> {
        this.clone()
    }
}

/// One typed field decoded from the current row.
pub trait Field: Sized {
    /// Returns the expected type on a mismatch, without the stored value.
    fn read(value: ValueRef<'_>) -> Result<Self, &'static str>;
}

/// Each scalar's write representation and the exact storage classes accepted on read.
macro_rules! scalar {
    ($ty:ty, $name:literal, $this:ident => $write:expr, $($pattern:pat => $read:expr),+) => {
        impl SqlValue for $ty {
            fn bind(&self) -> Value {
                let $this = self;
                $write
            }
        }

        impl Field for $ty {
            fn read(value: ValueRef<'_>) -> Result<Self, &'static str> {
                match value {
                    $($pattern => Ok($read),)+
                    _ => Err($name),
                }
            }
        }
    };
}

scalar!(i64, "int", n => Value::Integer(*n), ValueRef::Integer(n) => n);
scalar!(i32, "i32", n => Value::Integer(i64::from(*n)),
    ValueRef::Integer(n) => i32::try_from(n).map_err(|_| "i32")?);
scalar!(f32, "f32", n => Value::Real(f64::from(*n)),
ValueRef::Integer(n) => n as f32,
ValueRef::Real(n) => {
    let value = n as f32;
    if n.is_finite() && !value.is_finite() {
        return Err("f32");
    }
    value
});
scalar!(bool, "bool", b => Value::Integer(i64::from(*b)), ValueRef::Integer(n @ (0 | 1)) => n == 1);
scalar!(f64, "float", n => Value::Real(*n), ValueRef::Real(n) => n, ValueRef::Integer(n) => n as f64);
scalar!(Vec<u8>, "bytes", b => Value::Blob(b.clone()), ValueRef::Blob(b) => b.to_vec());
scalar!(String, "str", s => Value::Text(s.clone()), ValueRef::Text(s) => std::str::from_utf8(s).map_err(|_| "UTF-8")?.to_owned());

#[cfg(feature = "bigint")]
scalar!(crate::bigint::BigInt, "bigint", n => Value::Text(n.to_string()),
    ValueRef::Integer(n) => n.into(),
    ValueRef::Text(s) => crate::bigint::parse(std::str::from_utf8(s).map_err(|_| "UTF-8")?).ok_or("bigint")?);

impl<T: Field> Field for Option<T> {
    fn read(value: ValueRef<'_>) -> Result<Self, &'static str> {
        match value {
            ValueRef::Null => Ok(None),
            value => T::read(value).map(Some),
        }
    }
}
