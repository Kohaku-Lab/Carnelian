//! What a call may do with what it is given.

use std::collections::HashSet;

use crate::check::checker::Checker;
use crate::check::sharing::objects::CALL;
use crate::check::sharing::storing::copy;
use crate::check::sharing::{Node, Nodes, Site};
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::{Expr, ExprKind};
use crate::source::Span;
use crate::types::Type;

/// The `part` of a site for what a call puts into what it was lent.
const LENT: usize = 10;

impl Checker {
    /// Notes what a function of the program does. `key` is its class and its name, `args` has the
    /// object of a method first.
    pub fn call_effects(
        &mut self,
        key: &(Option<String>, String),
        args: &[&Expr],
        gives: &Type,
        span: Span,
    ) {
        let given: Vec<Nodes> = args.iter().map(|arg| self.nodes(arg)).collect();
        let types = self.changed_types(key);
        self.lends_apart(key, args, &given, &types);

        // What two arguments have in common may come together in one tree.
        for (at, nodes) in given.iter().enumerate() {
            given[..at].iter().for_each(|other| self.state.heap.overlap(nodes, other));
        }
        let all: Nodes = given.iter().flatten().cloned().collect();
        let pool = self.state.heap.reach(&all);

        // What was lent may have new objects everywhere, or those of the other arguments.
        for (arg, nodes) in args.iter().zip(&given) {
            if !matches!(arg.kind, ExprKind::Lend(_)) {
                continue;
            }
            // Only what the function changes can get new objects.
            if types.iter().any(|ty| !self.steps_of(ty).is_empty()) {
                let new = Node::made(Site::new(arg.span, LENT), arg.ty.clone());
                self.plant(&new);
                self.mix(nodes, &new, &types);
            }

            if self.does(&self.storing, key) {
                let others =
                    args.iter().zip(&given).filter(|(other, _)| !std::ptr::eq(*other, arg));
                let others: Nodes = others.flat_map(|(_, nodes)| nodes.iter().cloned()).collect();
                self.put_in(nodes, &others, &pool, arg.span);
            }
        }

        if self.has_identity(gives) {
            self.call_result(key, &pool, gives, span);
        }
    }

    /// Notes that the call may put everything in `pool` anywhere into what was lent, `others` being
    /// what it was given besides.
    fn put_in(&mut self, lent: &Nodes, others: &Nodes, pool: &Nodes, span: Span) {
        let targets = self.state.heap.reach(lent);
        self.joins(&targets, others);
        self.spread(lent, pool);

        self.lent_apart(&targets, pool, span);
    }

    /// Notes what the call gives. `pool` is everything that it was given.
    fn call_result(
        &mut self,
        key: &(Option<String>, String),
        pool: &Nodes,
        gives: &Type,
        span: Span,
    ) {
        let site = Site::new(span, CALL);
        let new = Node::made(site, gives.clone());
        self.plant(&new);

        let mut result = Nodes::from([new]);
        if self.does(&self.keeping, key) {
            if self.does(&self.doubling, key) {
                self.state.heap.repeating.extend(result.iter().cloned());
            }
            self.spread(&result, pool);

            // It may also be one of these things itself.
            let is_it = |one: &&Node| self.stands_for(gives.bare(), one.ty());
            if self.does(&self.returning, key) {
                result.extend(pool.iter().filter(is_it).cloned());
            }
        }
        self.state.heap.results.insert(site, result);
    }

    /// Notes that a call gives something that nobody else has.
    pub fn gives_new(&mut self, gives: &Type, span: Span) {
        let site = Site::new(span, CALL);
        let new = Node::made(site, gives.clone());
        self.plant(&new);
        self.state.heap.results.insert(site, Nodes::from([new]));
    }

    /// Whether a function is one of `these`, or a method of a trait or a class that one type has so.
    fn does(
        &self,
        these: &HashSet<(Option<String>, String)>,
        key: &(Option<String>, String),
    ) -> bool {
        these.contains(key) || these.iter().any(|one| self.may_run(key, one))
    }

    /// Whether a call of the function `key` may run the function `other`: the same, or a method that a type
    /// has in place of it.
    pub fn may_run(
        &self,
        key: &(Option<String>, String),
        other: &(Option<String>, String),
    ) -> bool {
        let ((Some(of), name), (Some(class), method)) = (key, other) else {
            return key == other;
        };
        let has_it = || {
            let kept = self.kept.get(class);
            self.is_kind_of(class, of) || kept.is_some_and(|kept| kept.contains(of))
        };
        name == method && has_it()
    }

    /// Checks that no changed or retained part of an argument occurs twice.
    fn lends_apart(
        &mut self,
        key: &(Option<String>, String),
        args: &[&Expr],
        given: &[Nodes],
        types: &[Type],
    ) {
        let trees: Vec<Nodes> = given.iter().map(|nodes| self.state.heap.reach(nodes)).collect();

        for (at, arg) in args.iter().enumerate() {
            if !matches!(arg.kind, ExprKind::Lend(_)) {
                continue;
            }

            let root = arg.root();
            let mut affected = trees[at].clone();
            if !self.does(&self.storing, key) && !self.does(&self.keeping, key) {
                affected.retain(|node| {
                    given[at].contains(node) || self.may_be_changed(types, node.ty())
                });
            }

            let looks = |other: &Expr| match &other.kind {
                ExprKind::Closure(one) => one.looks.iter().any(|one| one.root() == root),
                _ => false,
            };
            let is_same = |other: &usize| {
                let same_root = args[*other].root() == root;
                let changes = if same_root { &trees[at] } else { &affected };
                *other != at && (looks(args[*other]) || !changes.is_disjoint(&trees[*other]))
            };

            let message = match (0..args.len()).find(is_same) {
                Some(other) => Some((
                    args[other].span,
                    "this has something in common with what the call changes",
                )),
                None if self.state.heap.is_doubled(&given[at], &affected) => {
                    Some((arg.span, "this may hold the same value twice, and the call changes it"))
                }
                None => None,
            };

            let is_said = self.found.last().is_some_and(|one| one.span == arg.span);
            if let (Some((span, message)), false) = (message, is_said) {
                self.found.push(copy(Diagnostic::new(Kind::Type, span, message)));
                return;
            }
        }
    }
}
