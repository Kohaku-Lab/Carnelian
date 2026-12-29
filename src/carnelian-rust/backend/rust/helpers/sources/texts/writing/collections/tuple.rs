//! Tuples as text.

macro_rules! tuples {
    ($($($part:ident $at:tt)*;)*) => {$(
        impl<$($part: Repr),*> Repr for ($($part,)*) {
            fn write(&self, out: &mut String) {
                let parts: &[&dyn Repr] = &[$(&self.$at),*];
                out.push('(');
                for (at, part) in parts.iter().enumerate() {
                    *out += if at > 0 { ", " } else { "" };
                    part.write(out);
                }
                *out += if parts.len() == 1 { ",)" } else { ")" };
            }
        }
    )*};
}

tuples! {
    A 0;
    A 0 B 1;
    A 0 B 1 C 2;
    A 0 B 1 C 2 D 3;
    A 0 B 1 C 2 D 3 E 4;
    A 0 B 1 C 2 D 3 E 4 F 5;
    A 0 B 1 C 2 D 3 E 4 F 5 G 6;
    A 0 B 1 C 2 D 3 E 4 F 5 G 6 H 7;
}
