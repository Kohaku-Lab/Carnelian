//! Objects of which only the type is known.

use crate::check::checker::Checker;
use crate::check::sharing::{Node, Nodes, Step};
use crate::program::{is_public, Mode, VarId};
use crate::stdlib::ROOT;
use crate::types::{Type, TypeParam};

/// The steps to the positional fields of a tuple or a Rust tuple struct.
fn numbered(parts: &[Type]) -> Vec<(Step, Type)> {
    parts.iter().enumerate().map(|(i, ty)| (Step::Field(i.to_string()), ty.clone())).collect()
}

impl Checker {
    /// Whether two names for this value could observe a shared change.
    pub fn has_identity(&self, ty: &Type) -> bool {
        match ty.bare() {
            Type::Tuple(parts) => parts.iter().any(|part| self.has_identity(part)),
            Type::Class(name, _) if name.starts_with(ROOT) => {
                let Some(class) = self.blueprints.get(&name.path) else { return true };
                let changes = class.class.methods.iter().any(|method| {
                    method.receiver.as_ref().is_some_and(|r| r.mode == Mode::Mutable)
                });

                let fields = &self.heads[&name.path].params;
                changes
                    || fields.iter().any(|field| is_public(&field.name) && field.ty.can_change())
            }
            _ => ty.can_change(),
        }
    }

    /// The steps from a value of this type to what can change in it, each with its type.
    pub fn steps_of(&self, ty: &Type) -> Vec<(Step, Type)> {
        let steps = match ty.bare() {
            Type::List(item) | Type::Set(item) => vec![(Step::Item, (**item).clone())],
            Type::Dict(key, value) => {
                vec![(Step::Key, (**key).clone()), (Step::Item, (**value).clone())]
            }

            Type::Class(..) | Type::Any(..) => {
                let head = ty.bare().key().and_then(|name| self.heads.get(name));
                let fields = head.into_iter().flat_map(|head| &head.params);
                let inside = |of: &Type| self.inside(ty.bare(), of);
                fields.map(|one| (Step::Field(one.name.clone()), inside(&one.ty))).collect()
            }
            Type::Tuple(parts) => numbered(parts),
            Type::Rust(_) => {
                self.tuple_fields(ty.bare()).map_or_else(Vec::new, |parts| numbered(&parts))
            }

            Type::Enum(of) => {
                let heads = self.variants.get(&of.name).into_iter().flatten();
                let parts = heads.flat_map(|(name, head)| {
                    let step = move |part: &str| Step::Field(format!("{name}.{part}"));
                    head.params.iter().map(move |part| (step(&part.name), part.ty.clone()))
                });
                parts.collect()
            }
            _ => vec![],
        };

        let hidden =
            matches!(ty.bare(), Type::Param(_) | Type::Any(..)) && *ty.bare() != hidden_type();
        let hidden = hidden.then(|| (Step::Hidden, hidden_type()));

        let steps = steps.into_iter().filter(|(_, ty)| self.has_identity(ty));
        steps.map(|(step, ty)| (step, ty.bare().clone())).chain(hidden).collect()
    }

    /// Adds an object, and one for everything that its type says is in it.
    pub fn plant(&mut self, root: &Node) {
        self.plant_below(root, &mut Vec::new());
    }

    /// The same for an object inside of `above`. A type that comes again leads back to where it was.
    fn plant_below(&mut self, node: &Node, above: &mut Vec<Node>) {
        self.state.heap.begin(node);
        above.push(node.clone());

        for (step, ty) in self.steps_of(node.ty()) {
            let known = above.iter().position(|one| *one.ty() == ty);

            let child = match known {
                Some(at) => {
                    self.state.heap.several.extend(above[at..].iter().cloned());
                    above[at].clone()
                }
                None => {
                    let child = node.child(&step, &ty);
                    self.plant_below(&child, above);
                    child
                }
            };

            self.state.heap.put(node, &step, Nodes::from([child]));
        }
        above.pop();
    }

    /// Lets the variable of a parameter have what came in by it.
    pub fn given(&mut self, var: VarId, mode: Mode) {
        let ty = self.vars[var].ty.clone();
        if !self.has_identity(&ty) {
            return;
        }

        let root = Node::Given { var, path: Vec::new(), ty: ty.bare().clone() };
        self.plant(&root);
        let nodes = Nodes::from([root]);
        if mode == Mode::Read {
            let all = self.state.heap.reach(&nodes);
            self.state.heap.caller.extend(all);
        }
        self.state.heap.vars[var] = nodes;
    }

    /// Lets everything in `mine` of one of these `types` also have what is in `new` at the same step.
    pub fn mix(&mut self, mine: &Nodes, new: &Node, types: &[Type]) {
        let mut open = vec![(mine.clone(), new.clone())];
        let mut seen = std::collections::BTreeSet::new();

        while let Some((mine, new)) = open.pop() {
            if !seen.insert((mine.clone(), new.clone())) {
                continue;
            }

            for (step, _) in self.steps_of(new.ty()) {
                let children = self.state.heap.step(&Nodes::from([new.clone()]), &step);
                let there = self.state.heap.step(&mine, &step);
                for node in &mine {
                    if self.may_be_changed(types, node.ty()) {
                        self.state.heap.put(node, &step, children.clone());
                    }
                }
                open.extend(children.into_iter().map(|child| (there.clone(), child)));
            }
        }
    }

    /// Whether an object of type `given` may be where one of type `ty` is.
    pub fn stands_for(&self, ty: &Type, given: &Type) -> bool {
        match (ty, given) {
            (Type::Any(of, _), given) if self.is_one_of(given, of) => true,
            (ty, given) if *given == hidden_type() => {
                ty.can_change() && !matches!(ty, Type::Param(_)) || ty == given
            }
            (Type::Param(_), given) => given.can_change(),
            _ => ty == given,
        }
    }

    /// Lets every place in the trees below `roots` also have what fits there by its type.
    pub fn spread(&mut self, roots: &Nodes, pool: &Nodes) {
        for node in self.state.heap.reach(roots) {
            for (step, ty) in self.steps_of(node.ty()) {
                let is_it = |one: &&Node| self.stands_for(&ty, one.ty());
                let fits: Nodes = pool.iter().filter(is_it).cloned().collect();

                let heap = &mut self.state.heap;
                let again: Vec<Node> = fits.intersection(&heap.twice).cloned().collect();
                let again = again.into_iter().map(|one| (node.clone(), step.clone(), one));
                heap.often.extend(again);
                heap.put(&node, &step, fits);
            }
        }
    }
}

/// The type of everything in an object of which little is known.
fn hidden_type() -> Type {
    Type::Param(Box::new(TypeParam { name: "?".to_owned(), ..TypeParam::default() }))
}
