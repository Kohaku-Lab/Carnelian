//! Names for what is at a place, and new things for it.

use crate::form::plain::Plain;
use crate::form::rust::{Expr, Helper, StmtKind};
use crate::homes::{Held, Home, Layer};
use crate::layout;
use crate::steps::{Line, Link, Place, Slot};
use crate::types::{Chosen, Type};

impl Plain<'_> {
    /// Lets a slot be what is at a place.
    pub(super) fn names_place(&mut self, line: &Line, into: Slot, place: &Place) -> StmtKind {
        if place.path.is_empty() {
            let value = self.given(line, 0);
            return self.fill(into, value);
        }
        if let Some(name) = place.getter(self.body) {
            let getter = self.looked_at(place.root).method(&layout::field_name(name), vec![]);
            return self.fill(into, getter);
        }

        let error = self.body.slots[place.root].ty.error_family().is_some();
        if error && matches!(&place.path[..], [Link::Known]) {
            return self.proved_error(place.root, into);
        }
        if self.homes.kinds[into] == Home::Item {
            let value = self.item(into, place);
            return self.fill(into, value);
        }

        let is_changed =
            self.body.slots[into].is_part && self.homes.kinds[into] == Home::Change(Layer::Data);
        let value = match place.path.as_slice() {
            [link] if is_changed || self.cells.get(&into) == Some(&true) => {
                self.part_changed(place.root, link)
            }
            [link] if self.cells.contains_key(&into) => self.seen(place.root, link),
            [link] => self.read(into, place.root, link, line.number),
            _ => self.no_rust("a place further in"),
        };
        self.fill(into, value)
    }

    /// What one step inside of a slot is, as `into` has it.
    fn read(&mut self, into: Slot, root: Slot, link: &Link, step: usize) -> Expr {
        let line = self.places.line(self.span);

        match link {
            Link::Field(name) if self.body.slots[root].ty.template_item().is_some() => {
                self.inside(root).method(name, Vec::new())
            }
            Link::Field(name) => self.read_field(into, root, name),

            Link::Part(at) => {
                let of = Box::new(self.inside(root));
                let name = self.part_name(root, *at);
                self.tuple_part(into, root, *at, Expr::Field { of, name })
            }

            Link::Item(at) => {
                if self.item_of(root) == Helper::CharAt {
                    self.note_scan();
                }

                let of = self.looked_at(root);
                let at = self.name(*at);

                let found = self.help(self.item_of(root), vec![of, at, line]);
                // A byte is a small number in Rust, and an int here.
                match self.body.slots[root].ty.bare() {
                    Type::Bytes => Expr::call("i64::from", found.deref()),
                    _ => self.part(into, found),
                }
            }

            Link::Key(key) => {
                let of = self.looked_at(root);
                let key = self.key(*key);
                let found = self.help(Helper::Entry, vec![of, key, line]);
                self.part(into, found)
            }
            Link::Known => {
                self.known_part(root, into, line, self.homes.held[step][0].1 == Held::Move)
            }
        }
    }

    /// What stands one step inside of a slot, for somebody who changes it and has it alone.
    fn part_changed(&mut self, root: Slot, link: &Link) -> Expr {
        let line = self.places.line(self.span);
        let of = self.changed(root);

        match link {
            Link::Item(at) => {
                let at = self.name(*at);
                self.help(Helper::ItemMut, vec![of, at, line])
            }
            Link::Key(key) => {
                let key = self.key(*key);
                self.help(Helper::EntryMut, vec![of, key, line])
            }

            Link::Field(name) => Expr::BorrowMut(Box::new(self.changed_field(root, name))),
            Link::Known => {
                let nothing = Box::new(self.help(Helper::Nothing, vec![line]));
                let otherwise = Expr::Closure { params: Vec::new(), value: nothing };
                self.name(root).method("as_mut", vec![]).method("unwrap_or_else", vec![otherwise])
            }
            Link::Part(at) => {
                let of = Box::new(self.inside_changed(root));
                Expr::BorrowMut(Box::new(Expr::Field { of, name: at.to_string() }))
            }
        }
    }

    /// The field at a position in a tuple or a class pattern in a union.
    fn part_name(&self, root: Slot, at: usize) -> String {
        if let Type::Class(name, _) = &self.body.slots[root].ty {
            let mut all = self.program.classes.iter().chain(&self.program.others);
            if let Some(field) = all.find(|c| c.name == *name).and_then(|c| c.fields.get(at)) {
                return self.field(root, &field.name);
            }
        }
        at.to_string()
    }

    /// The part of a union or option after a successful test.
    fn known_part(&mut self, root: Slot, into: Slot, line: Expr, moves: bool) -> Expr {
        if let Some(one) = self.body.slots[root].ty.union() {
            let name = layout::type_name(&one.name);
            let tag = layout::variant_name(&self.body.slots[into].ty.tag());
            let subject = self.name(root);

            let variant = format!("{name}::{tag}");
            let found = if self.cases {
                Expr::Payload { value: Box::new(subject.borrow()), variant }
            } else {
                Expr::Written(vec![
                    Ok("(match &".to_owned()),
                    Err(subject),
                    Ok(format!(" {{ {variant}(part) => part, _ => unreachable!() }})")),
                ])
            };
            return self.part(into, found);
        }

        let nothing = Box::new(self.help(Helper::Nothing, vec![line]));
        let otherwise = Expr::Closure { params: Vec::new(), value: nothing };
        let of = self.inside(root);
        if moves || self.body.slots[into].ty.is_plain() {
            return of.method("unwrap_or_else", vec![otherwise]);
        }
        let found = of.method("as_ref", vec![]).method("unwrap_or_else", vec![otherwise]);
        self.part(into, found)
    }

    /// A reference to what is one step inside of something that is only shown.
    pub(super) fn seen(&mut self, root: Slot, link: &Link) -> Expr {
        let line = self.places.line(self.span);
        let of = self.looked_at(root);

        match link {
            Link::Item(at) => {
                if self.item_of(root) == Helper::CharAt {
                    self.note_scan();
                }
                let at = self.name(*at);
                self.help(self.item_of(root), vec![of, at, line])
            }
            Link::Key(key) => {
                let key = self.key(*key);
                self.help(Helper::Entry, vec![of, key, line])
            }

            Link::Field(name) if self.payloads.projected.contains(&root) => {
                self.projected_field(root, name, false)
            }
            Link::Field(name) => {
                let (of, name) = (Box::new(of), self.field(root, name));
                Expr::Field { of, name }.borrow()
            }
            Link::Part(at) => Expr::Field { of: Box::new(of), name: at.to_string() }.borrow(),
            Link::Known => self.no_rust("a name for such a part"),
        }
    }

    /// What finds the item with a number: a text has characters.
    fn item_of(&self, of: Slot) -> Helper {
        match self.body.slots[of].ty.bare() {
            Type::Str => Helper::CharAt,
            _ => Helper::Item,
        }
    }

    /// The name of a field in Rust.
    pub(crate) fn field(&self, of: Slot, name: &str) -> String {
        match self.body.slots[of].ty.bare() {
            Type::Distinct(..) => "0".to_owned(),
            Type::Rust(_) => name.to_owned(),
            Type::Class(class, _) => layout::field_path(self.program, &class.path, name),
            _ => layout::field_name(name),
        }
    }

    /// A key to look for.
    pub(crate) fn key(&mut self, key: Slot) -> Expr {
        match self.body.slots[key].ty.is_plain() {
            true => self.name(key).borrow(),
            false if self.stands(key) => self.seen_key(key),
            false => self.lent(key),
        }
    }

    /// Lets a place be what is in a slot.
    pub(super) fn puts(&mut self, line: &Line, place: &Place) -> Vec<StmtKind> {
        let value = self.given(line, 0);
        let (root, link) = match place.path.as_slice() {
            [] => return vec![self.rebind(place.root, value)],
            [link] => (place.root, link),
            _ => return vec![StmtKind::Value(self.no_rust("a new value further in"))],
        };

        let there = match link {
            Link::Field(name) => self.changed_field(root, name),

            Link::Part(at) => {
                Expr::Field { of: Box::new(self.inside_changed(root)), name: at.to_string() }
            }

            Link::Item(at) => {
                let of = if self.has_names(root) {
                    let at = Expr::Array(vec![self.name(*at)]).borrow();
                    let of = self.moving(root, "items", vec![at]);
                    Expr::BorrowMut(Box::new(of.deref()))
                } else {
                    self.changed(root)
                };
                let args = vec![of, self.name(*at), self.places.line(self.span)];
                self.help(Helper::ItemMut, args).deref()
            }

            Link::Key(_) => {
                let looked = self.key(self.homes.held[line.number][2].0);
                let key = self.given(line, 2);
                let of = match self.has_names(root) {
                    true => self.moving(root, "key", vec![looked]),
                    false => self.inside_changed(root),
                };
                return self.replaced(root, link, of.method("insert", vec![key, value]));
            }
            Link::Known => return vec![StmtKind::Value(self.no_rust("a new value for a part"))],
        };

        if !self.lets_go(root, link) {
            return vec![StmtKind::Assign { place: there, value }];
        }
        let args = vec![Expr::BorrowMut(Box::new(there)), value];
        let old = Expr::Call { function: "std::mem::replace".to_owned(), args };
        self.replaced(root, link, old)
    }

    /// Lets go of the old thing once nobody has the place open any more.
    fn replaced(&mut self, root: Slot, link: &Link, old: Expr) -> Vec<StmtKind> {
        if !self.lets_go(root, link) {
            return vec![StmtKind::Value(old)];
        }
        let name = self.names.fresh("old");
        let held = StmtKind::Let { mutable: false, name: name.clone(), ty: None, value: Some(old) };
        let release =
            self.release_old(self.stored_part(root, link).as_ref(), link, Expr::Name(name));
        vec![held, StmtKind::Value(release)]
    }

    /// Whether a destructor or a producer may run when a place is replaced.
    fn lets_go(&self, root: Slot, link: &Link) -> bool {
        self.stored_part(root, link)
            .is_none_or(|ty| ty.has_own_parts() || self.reach.runs_at_its_end(&ty))
    }

    /// The type of a value at one position inside a slot.
    fn stored_part(&self, root: Slot, link: &Link) -> Option<Type> {
        match (self.body.slots[root].ty.bare(), link) {
            (Type::List(item), Link::Item(_)) | (Type::Dict(_, item), Link::Key(_)) => {
                Some((**item).clone())
            }
            (Type::Tuple(parts), Link::Part(at)) => parts.get(*at).cloned(),

            (Type::Class(name, args), Link::Field(field)) => {
                let mut all = self.program.classes.iter().chain(&self.program.others);
                let class = all.find(|one| one.name == *name);
                let class = class?;
                let params = class.generics.iter().map(|param| param.name.clone());
                let chosen: Chosen = params.zip(args.iter().cloned()).collect();
                let field = class.fields.iter().find(|one| one.name == *field)?;
                Some(field.ty.with(&chosen))
            }
            _ => None,
        }
    }
}
