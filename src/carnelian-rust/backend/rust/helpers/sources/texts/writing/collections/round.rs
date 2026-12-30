//! What several names share as text, where it may hold itself.

macro_rules! once {
    ($([$($part:ident),*] $of:ty, $again:literal;)*) => {$(
        impl<$($part),*> Repr for std::rc::Rc<std::cell::RefCell<$of>> where $of: Repr {
            fn write(&self, out: &mut String) {
                carnelian_std::Once::write(&**self, $again, out, |out| self.borrow().write(out));
            }
        }
    )*};
}

once! {
    [T] Vec<T>, "[...]";
    [K, V] carnelian_std::Dict<K, V>, "{...}";
    [T] carnelian_std::Set<T>, "set(...)";
}
