//! What several names share as text, where things stand right in it and it may hold itself.

macro_rules! once_own {
    ($([$($part:ident),*] $of:ty, $again:literal;)*) => {$(
        impl<$($part),*> Repr for own::Shared<$of> where $of: Repr {
            fn write(&self, out: &mut String) {
                use carnelian_std::own::At as _;
                let place = own::place(self);
                carnelian_std::Once::write_at(place, $again, out, |out| self.borrow().write(out));
            }
        }
    )*};
}

once_own! {
    [T] Vec<T>, "[...]";
    [K, V] carnelian_std::Dict<K, V>, "{...}";
}
