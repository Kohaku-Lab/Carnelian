//! Where the players are kept. This module is Rust, and binds itself to Python.

use crate::rank::{top_names, Player};

/// The name of the best player.
pub fn champion(players: &[Player]) -> Option<String> {
    top_names(players, 1).pop()
}

/// What Python uses of this module.
#[cfg(feature = "python")]
pub mod python {
    use pyo3::prelude::*;

    use crate::rank::Player;

    /// Adds the functions to a module.
    pub fn add_to(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add_function(wrap_pyfunction!(champion, module)?)
    }

    /// The name of the best player, or None.
    #[pyfunction]
    fn champion(players: Vec<Player>) -> Option<String> {
        super::champion(&players)
    }
}
