//! Numbers that have only so much room, as text.

macro_rules! sized {
    ($($ty:ty)*) => {$(
        impl Repr for $ty {
            fn write(&self, out: &mut String) {
                *out += &self.to_string();
            }
        }
    )*};
}

sized! { i8 i16 i32 u8 u16 u32 u64 usize }

impl Repr for f32 {
    fn write(&self, out: &mut String) {
        *out += &float_text(f64::from(*self));
    }
}
