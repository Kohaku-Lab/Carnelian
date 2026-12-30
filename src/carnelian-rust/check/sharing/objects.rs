//! Which objects a value may be.

use crate::check::checker::Checker;
use crate::check::sharing::{Node, Nodes, Site, Step};
use crate::program::{Expr, ExprKind, Param, RustName};
use crate::source::Span;
use crate::types::builtins::{Function, Method};
use crate::types::Type;

/// The `part` of a site for what a call gives.
pub const CALL: usize = 1;
/// The `part` for a list or a dict that is made item by item.
const COLLECTED: usize = 2;
/// The first `part` for the defaults of a new object.
const DEFAULT: usize = 20;
/// The `part` for a value of the whole file, whose site is where its name stands.
pub const CONST: usize = 14;

impl Checker {
    /// The objects that a value may be. What it makes is made only once on a line.
    pub fn nodes(&mut self, value: &Expr) -> Nodes {
        if let ExprKind::Closure(_) = &value.kind {
            return self.seen_by(value);
        }
        if !self.has_identity(&value.ty) && !matches!(value.ty, Type::Function(_)) {
            return Nodes::new();
        }

        match &value.kind {
            ExprKind::Call { .. } | ExprKind::CallMethod { .. } | ExprKind::CallValue { .. }
                if matches!(value.ty, Type::Function(_)) =>
            {
                Nodes::new()
            }

            ExprKind::Local(var) => self.state.heap.vars[*var].clone(),
            ExprKind::Field { of, name } => self.part(of, &Step::Field(name.clone())),
            ExprKind::Part { of, at } => self.part(of, &Step::Field(at.to_string())),
            ExprKind::Index { of, .. } => self.index_nodes(of, value.span),
            ExprKind::Entry { of, .. } => self.part(of, &Step::Item),
            ExprKind::Const(one) => {
                let Some(one) = self.consts.get(&one.name) else { return Nodes::new() };
                self.const_node(one.span, one.value.ty.clone())
            }
            ExprKind::ClassConst { of, name, .. } => self.of_class_const(of, name),

            ExprKind::Known(inner) if inner.ty.union().is_some() => {
                self.part(inner, &Step::Field(format!("{}.0", value.ty.tag())))
            }
            ExprKind::Lend(inner)
            | ExprKind::Give(inner)
            | ExprKind::Some(inner)
            | ExprKind::AsAny(inner)
            | ExprKind::Open { value: inner, optional: _ }
            | ExprKind::Known(inner) => self.nodes(inner),
            ExprKind::Hold { body, .. } => self.nodes(body),
            ExprKind::Handled { call: one, .. } | ExprKind::View(one) => self.nodes(one),
            ExprKind::Leave(..) | ExprKind::Nothing | ExprKind::Broken => Nodes::new(),

            ExprKind::Choice { yes, no, .. } => {
                let (mut all, no) = (self.nodes(yes), self.nodes(no));
                all.extend(no);
                all
            }
            ExprKind::Method { method: Method::Get | Method::SetDefault, of, args } => {
                let mut all = self.part(of, &Step::Item);
                args.iter().skip(1).for_each(|default| all.extend(self.nodes(default)));
                all
            }
            _ => self.made(value),
        }
    }

    /// The object that a class or enum constant means. Everybody has it, so it never changes.
    fn of_class_const(&mut self, owner: &str, name: &str) -> Nodes {
        let Some(one) = self.class_consts.get(&(owner.to_owned(), name.to_owned())) else {
            return Nodes::new();
        };
        self.const_node(one.span, one.value.ty.clone())
    }

    /// Plants a constant node owned by the caller so it cannot be mutated.
    fn const_node(&mut self, span: Span, ty: Type) -> Nodes {
        let node = Node::made(Site::new(span, CONST), ty);
        let nodes = Nodes::from([node.clone()]);
        if !self.state.heap.inside.contains_key(&node) {
            self.plant(&node);
        }
        let all = self.state.heap.reach(&nodes);
        self.state.heap.caller.extend(all);
        nodes
    }

    /// What may be one step inside of a value.
    fn part(&mut self, of: &Expr, step: &Step) -> Nodes {
        let of = self.nodes(of);
        self.state.heap.step(&of, step)
    }

    /// A new object.
    fn made(&mut self, value: &Expr) -> Nodes {
        let site = Site::new(value.span, part_of(&value.kind));
        if let Some(known) = self.state.heap.results.get(&site) {
            return known.clone();
        }

        let node = Node::made(site, value.ty.clone());
        match &value.kind {
            ExprKind::List(items) | ExprKind::Set(items) => {
                self.hold(&node, items.iter().map(|one| (Step::Item, one)));
            }

            ExprKind::Dict(entries) => {
                let keys = entries.iter().map(|(key, _)| (Step::Key, key));
                let keys = keys.filter(|(_, key)| key.ty.can_change());
                self.hold(&node, keys.chain(entries.iter().map(|(_, one)| (Step::Item, one))));
            }
            ExprKind::Tuple(parts) => self.numbered(&node, parts),
            ExprKind::Rust(call) if matches!(call.name, RustName::Tuple(_)) => {
                self.numbered(&node, &call.args);
            }

            ExprKind::Make { class, args, .. } | ExprKind::Fields { class, args } => {
                let fields = self.fields_of(class, &value.ty);
                self.object(&node, &fields, "", args, value);
            }
            ExprKind::Variant { of, name, args } => {
                let mut heads = self.variants[of].iter();
                let fields = heads.find(|(one, _)| one == name).unwrap().1.params.clone();
                self.object(&node, &fields, &format!("{name}."), args, value);
            }

            // A new collection of what is in another.
            ExprKind::Slice { of, .. } | ExprKind::Method { method: Method::Copy, of, .. } => {
                self.items_from(&node, &[&**of]);
            }
            ExprKind::Sorted(sort) => self.items_from(&node, &[&sort.list]),
            ExprKind::Builtin { function: Function::Dict, args: parts }
            | ExprKind::Options { parts, .. }
            | ExprKind::Spread(parts) => self.items_from(&node, &parts.iter().collect::<Vec<_>>()),
            ExprKind::Join { left, right } | ExprKind::Arithmetic { left, right, .. } => {
                self.items_from(&node, &[&**left, &**right]);
            }

            kind if is_noted(kind) => self.not_known(value.span),
            _ => self.plant(&node),
        }

        let nodes = Nodes::from([node]);
        self.state.heap.results.insert(site, nodes.clone());
        nodes
    }

    /// Says that nobody knows what a value shares, unless something else is wrong already.
    fn not_known(&mut self, span: Span) {
        if self.found.is_empty() {
            let message = "the compiler cannot tell what this shares".to_owned();
            self.wrong_type(span, message, "put in a value of its own", "clone(...)".to_owned());
        }
    }

    /// The fields of an object of type `ty`, which is of this class.
    fn fields_of(&self, class: &str, ty: &Type) -> Vec<Param> {
        let fields = self.heads.get(class).into_iter().flat_map(|head| &head.params);
        fields.map(|f| Param { ty: self.inside(ty, &f.ty), ..f.clone() }).collect()
    }

    /// The arguments of a tuple or tuple struct, held under their positions.
    fn numbered(&mut self, node: &Node, parts: &[Expr]) {
        let fields = parts.iter().enumerate().map(|(i, part)| (Step::Field(i.to_string()), part));
        self.hold(node, fields);
    }

    /// Puts values into a new object. What several of them have in common is there twice.
    fn hold<'a>(&mut self, node: &Node, parts: impl Iterator<Item = (Step, &'a Expr)>) {
        let parts = parts.map(|(step, part)| (step, self.nodes(part))).collect();
        self.fill_new(node, parts);
    }

    /// Puts nodes into a new object.
    pub(super) fn fill_new(&mut self, node: &Node, parts: Vec<(Step, Nodes)>) {
        let heap = &mut self.state.heap;
        heap.begin(node);

        let mut there = Nodes::new();
        for (step, part) in parts {
            heap.overlap(&there, &part);
            heap.add(node, &step, &part);
            there.extend(part);
        }
    }

    /// Each omitted field has its own tree of fresh values at this call.
    fn object(&mut self, node: &Node, fields: &[Param], before: &str, args: &[Expr], value: &Expr) {
        let mut parts = Vec::new();
        for (at, (field, arg)) in fields.iter().zip(args).enumerate() {
            let omitted = match &value.kind {
                ExprKind::Make { left_out, .. } => left_out.contains(&at),
                _ => field.default.is_some() && arg.span == value.span,
            };

            let nodes = if omitted && self.has_identity(&arg.ty) {
                let default = Node::made(Site::new(value.span, DEFAULT + at), field.ty.clone());
                self.plant(&default);
                Nodes::from([default])
            } else {
                self.nodes(arg)
            };
            parts.push((Step::Field(format!("{before}{}", field.name)), nodes));
        }
        self.fill_new(node, parts);
    }

    /// Fills a new list with the items of others.
    fn items_from(&mut self, node: &Node, lists: &[&Expr]) {
        let lists: Vec<Nodes> = lists.iter().map(|list| self.nodes(list)).collect();
        self.new_from(node, &lists);
    }

    /// Fills a new list or dict with the items of others, each of which may be several.
    pub fn new_from(&mut self, node: &Node, lists: &[Nodes]) {
        let heap = &self.state.heap;
        let mut parts: Vec<(Step, Nodes)> =
            lists.iter().map(|list| (Step::Item, heap.step(list, &Step::Item))).collect();
        if matches!(node.ty(), Type::Dict(key, _) if key.can_change()) {
            parts.extend(lists.iter().map(|list| (Step::Key, heap.step(list, &Step::Key))));
        }
        let often: Vec<Nodes> = lists.iter().map(|list| heap.often_in(list)).collect();
        let repeated: Vec<Nodes> = lists.iter().map(|list| self.state.heap.repeat(list)).collect();

        self.fill_new(node, parts);
        let often = often.into_iter().chain(repeated).flatten();
        self.state.heap.often.extend(often.map(|one| (node.clone(), Step::Item, one)));
    }

    /// Adds an element to the list or dict that the comprehension at `span` makes.
    pub fn collect(&mut self, span: Span, ty: Type, element: &Expr) {
        self.collect_at(span, ty, &Step::Item, element);
    }

    /// The same for a key, or for anything else that is one step inside.
    pub fn collect_at(&mut self, span: Span, ty: Type, step: &Step, element: &Expr) {
        let node = Node::made(Site::new(span, COLLECTED), ty);
        let part = self.nodes(element);

        let heap = &mut self.state.heap;
        heap.inside.entry(node.clone()).or_default();
        heap.overlap(&Nodes::from([node.clone()]), &part);
        heap.add(&node, step, &part);
        heap.results.insert(Site::new(span, COLLECTED), Nodes::from([node]));
    }

    /// Notes what the comprehension at `span` gives, now that its loop is over.
    pub fn collected(&mut self, span: Span, ty: Type) {
        let site = Site::new(span, COLLECTED);
        let node = Node::made(site, ty);
        self.state.heap.inside.entry(node.clone()).or_default();
        self.state.heap.results.insert(site, Nodes::from([node]));
    }

    /// A value that stands for the one at `span` around it, and is the same.
    pub fn passed_on(&mut self, value: Expr, span: Span) -> (ExprKind, Type) {
        let part = part_of(&value.kind);
        let results = &mut self.state.heap.results;

        if let Some(nodes) = results.get(&Site::new(value.span, part)).cloned() {
            results.insert(Site::new(span, part), nodes);
        }
        (value.kind, value.ty)
    }
}

/// The `part` of the site for what this makes. Several values can stand at the same place.
fn part_of(kind: &ExprKind) -> usize {
    match kind {
        ExprKind::Call { .. } | ExprKind::CallMethod { .. } | ExprKind::Method { .. } => CALL,
        ExprKind::CallValue { .. } | ExprKind::CallStatic(_) => CALL,
        ExprKind::Comprehension(_)
        | ExprKind::SetComprehension(_)
        | ExprKind::DictComprehension(_) => COLLECTED,
        ExprKind::Slice { .. } => 3,
        ExprKind::Sorted(_) => 4,
        ExprKind::Join { .. } | ExprKind::Spread(_) | ExprKind::Options { .. } => 5,

        ExprKind::Make { .. } => 6,
        ExprKind::List(_) => 7,
        ExprKind::Dict(_) => 8,
        ExprKind::Tuple(_) => 11,
        ExprKind::Variant { .. } => 12,
        ExprKind::Set(_) => 13,
        _ => 9,
    }
}

/// Whether an object is noted where it is read. Without that nobody knows what is in it.
fn is_noted(kind: &ExprKind) -> bool {
    matches!(part_of(kind), CALL | COLLECTED)
        && !matches!(kind, ExprKind::SetComprehension(_))
        && !matches!(kind, ExprKind::Method { method, .. } if !matches!(method, Method::Pop | Method::PopItem))
}
