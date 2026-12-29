//! Reading and writing records directly in their destination types.

mod fields;
mod reader;
mod scalars;
mod values;
mod writer;

pub use fields::FieldError;
pub use reader::JsonReader;
pub use scalars::JsonToken;
pub use values::FromJson;
pub use writer::{JsonWriter, ToJson};
