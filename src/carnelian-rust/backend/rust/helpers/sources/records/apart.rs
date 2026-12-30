//! Copies that have nothing in common with what they were made of.

/// What can be copied with everything in it.
pub trait Apart {
    /// The copy.
    fn apart(&self) -> Self;
}

/// Gives a copy of a value in which nothing is anywhere else.
pub fn apart<T: Apart>(value: &T) -> T {
    value.apart()
}

macro_rules! as_they_are {
    ($($ty:ty)*) => { $(impl Apart for $ty { fn apart(&self) -> Self { self.clone() } })* };
}
as_they_are! { () bool i8 i16 i32 i64 u8 u16 u32 u64 usize f32 f64 String }

impl<T: Apart> Apart for Vec<T> {
    fn apart(&self) -> Self {
        self.iter().map(Apart::apart).collect()
    }
}

impl<T: Apart> Apart for Option<T> {
    fn apart(&self) -> Self {
        self.as_ref().map(Apart::apart)
    }
}

impl<T: Apart> Apart for Box<T> {
    fn apart(&self) -> Self {
        Box::new((**self).apart())
    }
}

impl<T: Apart> Apart for std::rc::Rc<std::cell::RefCell<T>> {
    fn apart(&self) -> Self {
        std::rc::Rc::new(std::cell::RefCell::new(self.borrow().apart()))
    }
}

impl<K: Apart + std::hash::Hash + Eq, V: Apart> Apart for carnelian_std::Dict<K, V> {
    fn apart(&self) -> Self {
        self.iter().map(|(key, value)| (key.apart(), value.apart())).collect()
    }
}

impl<T: Apart + std::hash::Hash + Eq> Apart for carnelian_std::Set<T> {
    fn apart(&self) -> Self {
        self.iter().map(Apart::apart).collect()
    }
}

macro_rules! side_by_side {
    ($($name:ident $at:tt)*) => {
        impl<$($name: Apart),*> Apart for ($($name,)*) {
            fn apart(&self) -> Self { ($(self.$at.apart(),)*) }
        }
    };
}
side_by_side! { A 0 }
side_by_side! { A 0 B 1 }
side_by_side! { A 0 B 1 C 2 }
side_by_side! { A 0 B 1 C 2 D 3 }
side_by_side! { A 0 B 1 C 2 D 3 E 4 }
side_by_side! { A 0 B 1 C 2 D 3 E 4 F 5 }
side_by_side! { A 0 B 1 C 2 D 3 E 4 F 5 G 6 }
side_by_side! { A 0 B 1 C 2 D 3 E 4 F 5 G 6 H 7 }
