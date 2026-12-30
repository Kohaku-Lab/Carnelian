//! What stands right inside of the objects of a class.

use std::collections::BTreeSet;
use std::sync::Arc;

use crate::check::checker::Checker;
use crate::types::Type;

impl Checker {
    /// The fields of all classes known here that are `own`.
    pub fn own_fields(&mut self) -> Arc<BTreeSet<(String, String)>> {
        let heads = &self.heads;
        let all = self.own_fields.get_or_insert_with(|| {
            let classes = heads.iter().filter(|(_, head)| head.is_class);
            let fields = classes.flat_map(|(class, head)| {
                let own = head.params.iter().filter(|one| matches!(one.ty, Type::Own(_)));
                own.map(|one| (class.to_string(), one.name.clone()))
            });
            Arc::new(fields.collect())
        });
        all.clone()
    }
}
