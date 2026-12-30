//! Program to the few forms the backends know. What the language means is decided here.

pub mod forms;

mod constants;
mod copies;
mod declarations;
mod errors;
mod failing;
mod named;
mod names;
mod plan;
mod python;
mod statements;
mod stepped;
mod types;
mod values;

pub use declarations::lower;
pub use errors::set_names;
pub(crate) use names::method_name;
pub use names::{
    const_name, copy_name, has_upper, is_lower_type, module_name, name, type_name, variant_name,
};
