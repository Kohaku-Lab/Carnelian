//! What a call may do with what it is given.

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
        self.lends_apart(args, &given);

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
            let new = Node::made(Site::new(arg.span, LENT), arg.ty.clone());
            self.plant(&new);
            self.mix(nodes, &new);

            if self.storing.contains(key) {
                let others =
                    args.iter().zip(&given).filter(|(other, _)| !std::ptr::eq(*other, arg));
                let others: Nodes = others.flat_map(|(_, nodes)| nodes.iter().cloned()).collect();
                self.put_in(nodes, &others, &pool, arg.span);
            }
        }

        if gives.can_change() {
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
        if self.keeping.contains(key) {
            self.spread(&result, pool);
            result.extend(pool.iter().filter(|one| one.ty() == gives.bare()).cloned());
        }
        self.state.heap.results.insert(site, result);
    }

    /// Checks that what is lent has nothing in common with the other arguments, and nothing twice.
    fn lends_apart(&mut self, args: &[&Expr], given: &[Nodes]) {
        let trees: Vec<Nodes> = given.iter().map(|nodes| self.state.heap.reach(nodes)).collect();

        for (at, arg) in args.iter().enumerate() {
            if !matches!(arg.kind, ExprKind::Lend(_)) {
                continue;
            }

            let is_same = |other: &usize| *other != at && !trees[at].is_disjoint(&trees[*other]);
            let message = match (0..args.len()).find(is_same) {
                Some(other) => Some((
                    args[other].span,
                    "this has something in common with what the call changes",
                )),
                None if !self.state.heap.doubled(&given[at]).is_empty() => {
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
