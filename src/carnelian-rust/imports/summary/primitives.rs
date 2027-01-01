//! Stable numeric primitive functions from Rust 1.97 rustdoc.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use crate::imports::Shape;

/// The size of a pointer in the compiled program, queried only by native byte arrays.
#[derive(Clone)]
pub struct PointerBytes(Arc<dyn Fn() -> Result<usize, String> + Send + Sync>);

impl PointerBytes {
    /// One answer shared by every module in the same compilation.
    pub fn new(query: impl Fn() -> Result<usize, String> + Send + Sync + 'static) -> Self {
        let bytes = OnceLock::new();
        Self(Arc::new(move || bytes.get_or_init(&query).clone()))
    }
}

impl Default for PointerBytes {
    fn default() -> Self {
        Self::new(|| Ok(size_of::<usize>()))
    }
}

/// One signature with fixed numeric widths and a possible receiver.
pub struct Primitive {
    pub method: bool,
    pub takes: Vec<Shape>,
    pub gives: Shape,
}

/// The signature for an inherent function on one numeric type.
pub fn primitive(
    owner: &str,
    name: &str,
    bytes: &PointerBytes,
) -> Option<Result<Primitive, String>> {
    /// Primitive signatures indexed by receiver type and function name.
    type Table = HashMap<&'static str, HashMap<&'static str, &'static str>>;
    static METHODS: OnceLock<Table> = OnceLock::new();
    let methods = METHODS.get_or_init(|| {
        let mut methods = Table::new();
        for row in include_str!("primitives.txt").lines() {
            let (owner, rest) = row.split_once(' ').expect("primitive width");
            let (name, signature) = rest.split_once(' ').expect("primitive name");
            methods.entry(owner).or_default().insert(name, signature);
        }
        methods
    });

    let mut words = methods.get(owner)?.get(name)?.split_whitespace();
    let method = words.next()? == "method";
    let gives = words.next()?;
    let takes = words.map(|word| shape(word, bytes)).collect::<Result<Vec<_>, _>>();
    Some(takes.and_then(|takes| Ok(Primitive { method, takes, gives: shape(gives, bytes)? })))
}

/// A scalar, byte array, pair or optional result.
fn shape(word: &str, bytes: &PointerBytes) -> Result<Shape, String> {
    if let Some(inner) = word.strip_prefix('?') {
        return Ok(Shape::Maybe(Box::new(shape(inner, bytes)?)));
    }
    if let Some((left, right)) = word.split_once(',') {
        return Ok(Shape::Tuple(vec![shape(left, bytes)?, shape(right, bytes)?]));
    }
    if let Some(width) = word.strip_prefix("bytes:") {
        let len = if width == "usize" { (bytes.0)()? } else { width.parse().expect("byte width") };
        return Ok(Shape::Array { len, borrowed: false });
    }

    Ok(match word {
        "bool" => Shape::Bool,
        "f32" => Shape::SmallFloat,
        "f64" => Shape::Float,
        _ => Shape::Int(word.to_owned()),
    })
}
