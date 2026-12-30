//! What several names share as text, where it may hold itself.

macro_rules! once {
    ($([$($part:ident),*] $of:ty, $again:literal;)*) => {$(
        impl<$($part),*> Repr for Shared<$of> where $of: Repr {
            fn write(&self, out: &mut String) {
                carnelian_std::Once::write_at(place(self), $again, out, |out| self.borrow().write(out));
            }
        }
    )*};
}

once! {
    [T] Vec<T>, "[...]";
    [K, V] carnelian_std::Dict<K, V>, "{...}";
    [T] carnelian_std::Set<T>, "set(...)";
}
