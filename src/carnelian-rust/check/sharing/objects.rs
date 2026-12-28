//! Which objects a value may be.

use crate::check::checker::Checker;
use crate::check::sharing::{Node, Nodes, Site, Step};
use crate::program::{Expr, ExprKind};
use crate::source::Span;
use crate::types::builtins::Method;
use crate::types::Type;

/// The `part` of a site for what a call gives.
pub const CALL: usize = 1;
/// The `part` for a list or a dict that is made item by item.
const COLLECTED: usize = 2;
/// The first `part` for the defaults of a new object.
const DEFAULT: usize = 20;

impl Checker {
    /// The objects that a value may be. What it makes is made only once on a line.
    pub fn nodes(&mut self, value: &Expr) -> Nodes {
        if !value.ty.can_change() {
            return Nodes::new();
        }

        match &value.kind {
            ExprKind::Local(var) => self.state.heap.vars[*var].clone(),
            ExprKind::Field { of, name } => self.part(of, &Step::Field(name.clone())),
            ExprKind::Index { of, .. } | ExprKind::Entry { of, .. } => self.part(of, &Step::Item),

            ExprKind::Lend(inner)
            | ExprKind::Give(inner)
            | ExprKind::Some(inner)
            | ExprKind::Known(inner) => self.nodes(inner),
            ExprKind::Hold { body, .. } => self.nodes(body),
            ExprKind::Handled { call, .. } => self.nodes(call),
            ExprKind::Leave(_) | ExprKind::Nothing | ExprKind::Broken => Nodes::new(),

            ExprKind::Choice { yes, no, .. } => {
                let (mut all, no) = (self.nodes(yes), self.nodes(no));
                all.extend(no);
                all
            }
            ExprKind::Method { method: Method::Get, of, args } => {
                let mut all = self.part(of, &Step::Item);
                args.iter().skip(1).for_each(|default| all.extend(self.nodes(default)));
                all
            }
            _ => self.made(value),
        }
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
            ExprKind::List(items) => self.hold(&node, items.iter().map(|one| (Step::Item, one))),
            ExprKind::Dict(entries) => {
                self.hold(&node, entries.iter().map(|(_, one)| (Step::Item, one)));
            }
            ExprKind::Make { class, args } => self.object(&node, class, args, value.span),

            // A new list of what is in another.
            ExprKind::Slice { of, .. } => self.items_from(&node, &[&**of]),
            ExprKind::Sorted(sort) => self.items_from(&node, &[&sort.list]),
            ExprKind::Join { left, right } => self.items_from(&node, &[&**left, &**right]),

            // These are noted where they are read. Without that nobody knows what is in them.
            ExprKind::Call { .. }
            | ExprKind::CallMethod { .. }
            | ExprKind::Method { method: Method::Pop, .. }
            | ExprKind::Comprehension(_)
            | ExprKind::DictComprehension(_) => {
                if self.found.is_empty() {
                    let message = "the compiler cannot tell what this shares".to_owned();
                    let write = "clone(...)".to_owned();
                    self.wrong_type(value.span, message, "put in a value of its own", write);
                }
            }

            _ => self.plant(&node),
        }

        let nodes = Nodes::from([node]);
        self.state.heap.results.insert(site, nodes.clone());
        nodes
    }

    /// Puts values into a new object. What several of them have in common is there twice.
    fn hold<'a>(&mut self, node: &Node, parts: impl Iterator<Item = (Step, &'a Expr)>) {
        let parts: Vec<(Step, Nodes)> =
            parts.map(|(step, part)| (step, self.nodes(part))).collect();
        self.fill_new(node, parts);
    }

    /// Puts nodes into a new object.
    fn fill_new(&mut self, node: &Node, parts: Vec<(Step, Nodes)>) {
        let heap = &mut self.state.heap;
        heap.begin(node);

        let mut there = Nodes::new();
        for (step, part) in parts {
            heap.overlap(&there, &part);
            heap.add(node, &step, &part);
            there.extend(part);
        }
    }

    /// A new object of a class. Its defaults are made anew for each.
    fn object(&mut self, node: &Node, class: &str, args: &[Expr], span: Span) {
        let fields = self.heads.get(class).map_or(Vec::new(), |head| head.params.clone());
        let mut parts = Vec::new();

        for (at, (field, arg)) in fields.iter().zip(args).enumerate() {
            let is_written = span.start <= arg.span.start && arg.span.end <= span.end;
            let nodes = if is_written || !arg.ty.can_change() {
                self.nodes(arg)
            } else {
                let default = Node::made(Site::new(span, DEFAULT + at), field.ty.clone());
                self.plant(&default);
                Nodes::from([default])
            };
            parts.push((Step::Field(field.name.clone()), nodes));
        }
        self.fill_new(node, parts);
    }

    /// Fills a new list with the items of others.
    fn items_from(&mut self, node: &Node, lists: &[&Expr]) {
        let lists: Vec<Nodes> = lists.iter().map(|list| self.nodes(list)).collect();
        let heap = &self.state.heap;
        let parts = lists.iter().map(|list| (Step::Item, heap.step(list, &Step::Item))).collect();
        let often: Vec<Nodes> = lists.iter().map(|list| heap.often_in(list)).collect();

        self.fill_new(node, parts);
        let often = often.into_iter().flatten();
        self.state.heap.often.extend(often.map(|one| (node.clone(), Step::Item, one)));
    }

    /// Adds an element to the list or dict that the comprehension at `span` makes.
    pub fn collect(&mut self, span: Span, ty: Type, element: &Expr) {
        let node = Node::made(Site::new(span, COLLECTED), ty);
        let part = self.nodes(element);

        let heap = &mut self.state.heap;
        heap.inside.entry(node.clone()).or_default();
        heap.overlap(&Nodes::from([node.clone()]), &part);
        heap.add(&node, &Step::Item, &part);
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

    /// Takes an item out of a list, or an entry out of a dict, in the call at `span`.
    pub fn take_out(&mut self, of: &Expr, span: Span) {
        let lists = self.nodes(of);
        let heap = &mut self.state.heap;
        let items = heap.step(&lists, &Step::Item);
        let taken = heap.focus(&items, Site::new(span, Site::FOCUS));

        // It is gone from there, unless it may be there twice, or was in another list.
        let is_alone = heap.reach(&taken).is_disjoint(&heap.twice);
        if let (1, true, Some(list)) = (lists.len(), is_alone, lists.first()) {
            if heap.is_one(list) {
                if let Some(items) =
                    heap.inside.get_mut(list).and_then(|steps| steps.get_mut(&Step::Item))
                {
                    items.retain(|one| !taken.contains(one));
                }
            }
        }
        heap.results.insert(Site::new(span, CALL), taken);
    }
}

/// The `part` of the site for what this makes. Several values can stand at the same place.
fn part_of(kind: &ExprKind) -> usize {
    match kind {
        ExprKind::Call { .. } | ExprKind::CallMethod { .. } | ExprKind::Method { .. } => CALL,
        ExprKind::Comprehension(_) | ExprKind::DictComprehension(_) => COLLECTED,
        ExprKind::Slice { .. } => 3,
        ExprKind::Sorted(_) => 4,
        ExprKind::Join { .. } => 5,
        ExprKind::Make { .. } => 6,
        ExprKind::List(_) => 7,
        ExprKind::Dict(_) => 8,
        _ => 9,
    }
}
