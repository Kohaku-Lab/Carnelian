//! Types of Rust that the language has something for.

/// The type of a parameter or of a result. The language says less, and Rust needs to know the rest.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Shape {
    /// `()`
    Nothing,
    Bool,
    /// `f64`
    Float,
    /// `f32`
    SmallFloat,
    /// An int of Rust, by its name. The language has one that goes as far as `i64`.
    Int(String),
    /// `char`
    Char,
    /// `&str`
    Text,
    /// `String`
    OwnText,
    /// A `BTreeMap<String, String>` passed to a conversion bound.
    TextMap,
    /// `Cow<str>`
    EitherText,
    /// `&[u8]`
    Bytes,
    /// A writable byte slice, borrowed for the duration of the call.
    MutBytes,
    /// `Vec<u8>`
    OwnBytes,
    /// `Cow<[u8]>`
    EitherBytes,
    /// `bytes::Bytes`
    Buffer,
    /// A fixed-size byte array or a shared reference to it.
    Array {
        len: usize,
        borrowed: bool,
    },
    /// `&Path`
    Path,
    /// `&[T]`
    Items(Box<Shape>),
    /// `Vec<T>`
    List(Box<Shape>),
    Maybe(Box<Shape>),
    Tuple(Vec<Shape>),
    /// A type of a crate, by its path, with the types that it is used with.
    Type(String, Vec<Shape>),
    /// `&T` of such a type.
    TypeRef(String, Vec<Shape>),
    /// `&mut T` of such a type.
    TypeMut(String, Vec<Shape>),
    /// A type that is chosen by whoever uses it, by its name.
    Open(String),
    /// `&T` of such a one.
    OpenRef(String),
    /// `&mut B` with an open buffer type.
    OpenMut(String),
    /// `&T` of a type that was chosen for it.
    Seen(Box<Shape>),
    /// A function that is called by the crate.
    Function(Box<Closure>),
    /// An async request handler with its argument tuple and shared state.
    Handler(Box<Shape>, Box<Shape>),
    /// A value, or the error with this path. Only an iterator gives such things.
    Fallible(Box<Shape>, String),
    /// An opaque iterator with this item type.
    Iterator(Box<Shape>),
}

/// The receiver Rust gives a closure when calling it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum CallKind {
    #[default]
    Fn,
    FnMut,
    FnOnce,
}

/// What a callback must allow its caller to do with it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Bounds {
    pub kind: CallKind,
    pub is_static: bool,
    pub send: bool,
    pub sync: bool,
}

/// What a function takes and gives that a crate calls.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Closure {
    pub bounds: Bounds,
    pub takes: Vec<Shape>,
    pub gives: Shape,
    /// The path of the error that it may give instead.
    pub raises: Option<String>,
}

impl Shape {
    /// A generic data type instantiated with a Rust reference, not the data itself.
    pub fn has_borrowed_argument(&self) -> bool {
        let (Self::Type(_, args) | Self::TypeRef(_, args) | Self::TypeMut(_, args)) = self else {
            return false;
        };
        args.iter().any(|part| part.has(&Self::is_reference))
    }

    /// A reference whose lifetime belongs to its input.
    pub fn is_reference(&self) -> bool {
        if matches!(self, Self::MutBytes | Self::OpenMut(_)) {
            return true;
        }

        matches!(
            self,
            Self::Seen(_)
                | Self::TypeRef(..)
                | Self::OpenRef(_)
                | Self::TypeMut(..)
                | Self::Text
                | Self::Bytes
                | Self::Items(_)
                | Self::Path
                | Self::Array { borrowed: true, .. }
        )
    }

    /// Whether whoever gets it keeps it.
    pub fn is_kept(&self) -> bool {
        match self {
            Shape::OwnText | Shape::OwnBytes | Shape::List(_) => true,
            Shape::Type(..) | Shape::Open(_) | Shape::Tuple(_) => true,
            Shape::Maybe(inner) => inner.is_kept(),
            _ => false,
        }
    }

    /// Whether it is a part of something, which can be changed there.
    pub fn is_part(&self) -> bool {
        matches!(self, Shape::TypeMut(..))
    }

    /// Values that need conversion at a crate boundary, even inside a callback.
    pub fn converted(&self) -> bool {
        matches!(self, Shape::SmallFloat | Shape::Char | Shape::EitherText | Shape::Array { .. })
            || self.returned_bytes()
            || self.is_other_int()
    }

    /// Byte buffers that Rust can return as owned bytes.
    pub fn returned_bytes(&self) -> bool {
        matches!(self, Shape::EitherBytes | Shape::Buffer)
    }

    /// Whether it is an int that is not the one of the language.
    pub fn is_other_int(&self) -> bool {
        matches!(self, Shape::Int(name) if name != "i64")
    }

    /// The same as a value of its own, where it is one that somebody only lends.
    pub fn owned(self) -> Shape {
        match self {
            Shape::Text | Shape::Path => Shape::OwnText,
            Shape::Bytes => Shape::OwnBytes,
            Shape::Items(item) => Shape::List(item),
            Shape::TypeRef(path, args) => Shape::Type(path, args),
            Shape::OpenRef(name) => Shape::Open(name),
            Shape::Seen(one) => *one,
            other => other,
        }
    }

    /// The same as somebody lends it who keeps it, if the language has something for that.
    pub fn lent(self) -> Option<Shape> {
        Some(match self {
            Shape::OwnText | Shape::Text => Shape::Text,
            Shape::OwnBytes | Shape::Bytes => Shape::Bytes,
            Shape::List(item) | Shape::Items(item) => Shape::Items(item),
            Shape::Type(path, args) => Shape::TypeRef(path, args),
            Shape::Open(name) => Shape::OpenRef(name),
            Shape::Bool | Shape::Float | Shape::SmallFloat | Shape::Char | Shape::Int(_) => self,
            _ => return None,
        })
    }

    /// The shapes that it is made of.
    pub fn parts(&self) -> Vec<&Shape> {
        match self {
            Shape::Items(one) | Shape::List(one) | Shape::Maybe(one) | Shape::Seen(one) => {
                vec![one]
            }
            Shape::Fallible(one, _) | Shape::Iterator(one) => vec![one],
            Shape::Tuple(all) | Shape::Type(_, all) => all.iter().collect(),
            Shape::TypeRef(_, all) | Shape::TypeMut(_, all) => all.iter().collect(),
            Shape::Function(one) => one.takes.iter().chain([&one.gives]).collect(),
            Shape::Handler(tuple, state) => vec![tuple, state],
            _ => Vec::new(),
        }
    }

    /// The same with `change` done to every shape in it, and to it at last.
    pub fn mapped(&self, change: &mut dyn FnMut(Shape) -> Shape) -> Shape {
        let made = match self {
            Shape::Tuple(parts) => Shape::Tuple(all_mapped(parts, change)),
            Shape::Type(path, args) => Shape::Type(path.clone(), all_mapped(args, change)),
            Shape::TypeRef(path, args) => Shape::TypeRef(path.clone(), all_mapped(args, change)),
            Shape::TypeMut(path, args) => Shape::TypeMut(path.clone(), all_mapped(args, change)),

            Shape::Items(one) => Shape::Items(Box::new(one.mapped(change))),
            Shape::List(one) => Shape::List(Box::new(one.mapped(change))),
            Shape::Maybe(one) => Shape::Maybe(Box::new(one.mapped(change))),
            Shape::Seen(one) => Shape::Seen(Box::new(one.mapped(change))),
            Shape::Iterator(one) => Shape::Iterator(Box::new(one.mapped(change))),
            Shape::Fallible(one, error) => {
                Shape::Fallible(Box::new(one.mapped(change)), error.clone())
            }

            Shape::Handler(tuple, state) => {
                Shape::Handler(Box::new(tuple.mapped(change)), Box::new(state.mapped(change)))
            }
            Shape::Function(one) => Shape::Function(Box::new(Closure {
                bounds: one.bounds,
                takes: all_mapped(&one.takes, change),
                gives: one.gives.mapped(change),
                raises: one.raises.clone(),
            })),
            other => other.clone(),
        };
        change(made)
    }

    /// Whether `is_it` holds for it or for something in it.
    pub fn has(&self, is_it: &dyn Fn(&Shape) -> bool) -> bool {
        is_it(self) || self.parts().into_iter().any(|one| one.has(is_it))
    }
}

/// Each of these with `change` done to it.
fn all_mapped(shapes: &[Shape], change: &mut dyn FnMut(Shape) -> Shape) -> Vec<Shape> {
    shapes.iter().map(|one| one.mapped(change)).collect()
}
