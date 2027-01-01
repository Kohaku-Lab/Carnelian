//! Names for things that stand right inside of others, and what is asked before those move.

use crate::contracts::Moves;
use crate::form::plain::Plain;
use crate::form::rust::Expr;
use crate::homes::{Home, Layer};
use crate::steps::{Link, Place, Slot};
use crate::types::Type;

impl Plain<'_> {
    /// An owned part comes straight out of an unpacked tuple.
    pub(super) fn tuple_part(&mut self, into: Slot, root: Slot, at: usize, field: Expr) -> Expr {
        if !self.body.slots[into].is_own {
            return self.at_place(into, field);
        }

        if let Type::Tuple(parts) = &self.body.slots[root].ty {
            if let Some(ty @ Type::Rust(_)) = parts.get(at) {
                if crate::homes::is_behind(ty) {
                    return self.taken(ty, field);
                }
            }
        }
        field
    }

    /// A name that the thing around it knows of.
    pub(super) fn item(&mut self, into: Slot, place: &Place) -> Expr {
        let [link] = place.path.as_slice() else { return self.no_rust("a name further in") };

        // Nobody can move what this function is only shown.
        if matches!(self.homes.kinds[place.root], Home::View(Layer::Data) | Home::Change(_)) {
            let found = self.seen(place.root, link);
            return Expr::call("carnelian_std::own::Lent::new", found);
        }

        let name = self.name(place.root);
        let is_guest = self.homes.guests[place.root] && !self.homes.guests[into];
        let of = match (self.anywhere[place.root], is_guest) {
            // It is a reference already.
            (true, _) => name,
            (_, true) => name.borrow(),
            _ => name.method("clone", vec![]),
        };
        let line = self.stop_text();

        let (kind, at) = match link {
            Link::Item(at) => ("Item", self.name(*at)),
            Link::Key(key) => ("Entry", self.another(*key)),
            Link::Field(field) => {
                let name = self.field(place.root, field);
                let way = |sign: &str| Expr::Name(format!("|one| {sign}one.{name}"));
                let args = vec![of, Expr::Text(field.clone()), way("&"), way("&mut ")];
                return Expr::Call { function: "carnelian_std::own::Field::new".to_owned(), args };
            }
            Link::Known => {
                let function = "carnelian_std::own::Present::new".to_owned();
                return Expr::Call { function, args: vec![of, line] };
            }
            _ => return self.no_rust("a name for such a part"),
        };
        let function = format!("carnelian_std::own::{kind}::new");
        Expr::Call { function, args: vec![of, at, line] }
    }

    /// What a stop here says first.
    fn stop_text(&self) -> Expr {
        Expr::Text(self.places.site(self.span))
    }

    /// Whether a thing knows of names for what stands in it.
    pub(super) fn has_names(&self, slot: Slot) -> bool {
        self.is_behind(slot) && self.body.slots[slot].ty.bare().has_own_parts()
    }

    /// The writable field, on a concrete object or the actual failure held by a carrier.
    pub(in crate::form) fn changed_field(&mut self, root: Slot, name: &str) -> Expr {
        if self.payloads.projected.contains(&root) {
            return self.projected_field(root, name, true).deref();
        }
        let of = match self.is_own_field(root, name) {
            true => self.moving(root, "field", vec![Expr::Text(name.to_owned())]),
            false => self.inside_changed(root),
        };
        Expr::Field { of: Box::new(of), name: self.field(root, name) }
    }

    /// Whether a field has its thing itself, so that names may lead there.
    pub(super) fn is_own_field(&self, of: Slot, name: &str) -> bool {
        let Type::Class(class, _) = self.body.slots[of].ty.bare() else { return false };
        let mut all = self.program.classes.iter().chain(&self.program.others);
        let fields = all.find(|one| one.name == *class).map(|one| &one.fields);
        let field = fields.and_then(|all| all.iter().find(|one| one.name == name));
        self.is_behind(of) && field.is_some_and(|one| matches!(one.ty, Type::Own(_)))
    }

    /// The thing to change it, once nobody has a name for what would move.
    pub(super) fn moving(&mut self, slot: Slot, what: &str, about: Vec<Expr>) -> Expr {
        let of = self.lent(slot);
        let args = [vec![of], about, vec![self.stop_text()]].concat();
        Expr::Call { function: format!("carnelian_std::own::moving::{what}"), args }
    }

    /// The same for an operation, by what its contract says that it moves.
    pub(super) fn asked(&mut self, slot: Slot, moves: Moves, args: &[Slot]) -> Expr {
        let is_dict = matches!(self.body.slots[slot].ty.bare(), Type::Dict(..));
        match moves {
            Moves::Nothing => self.inside_changed(slot),
            Moves::Last if is_dict => self.moving(slot, "last_entry", Vec::new()),
            Moves::Last => self.moving(slot, "from_item", vec![Expr::Int(-1)]),

            Moves::Behind(at) => {
                let at = args.get(at).map_or(Expr::Int(-1), |at| self.name(*at));
                self.moving(slot, "from_item", vec![at])
            }
            Moves::Key(at) => {
                let key = args.get(at).map(|key| self.looked_at(*key));
                self.moving(slot, "key", key.into_iter().collect())
            }
            Moves::Both(one, other) => {
                let both = [one, other].map(|at| self.name(args[at])).to_vec();
                self.moving(slot, "swapped", both)
            }
            Moves::All => self.moving(slot, "anything", Vec::new()),
        }
    }
}
