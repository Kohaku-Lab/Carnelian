//! What stands for an object.

use crate::program::VarId;
use crate::source::Span;
use crate::types::Type;

/// One step from an object to something in it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
    Field(String),
    /// Some item of a list, or some value of a dict.
    Item,
    /// Some key of a dict.
    Key,
    /// Everything in an object of which only a trait or the class above is known.
    Hidden,
}

/// Where in a program something is made. One place can make several things.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Site {
    pub start: usize,
    pub end: usize,
    pub part: usize,
}

/// When something was made, as the loops around that place count.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Age {
    /// In the turn at hand.
    New,
    /// In this turn or an earlier one, and still there when the next one begins.
    Kept,
    /// In an earlier turn.
    Past,
    /// Before the loop at this place began, which is in another one.
    Before(usize, usize),
}

/// An object, or several that the check cannot tell apart.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Node {
    /// What came in by a parameter, or is at `path` inside of that.
    Given { var: VarId, path: Vec<Step>, ty: Type },
    /// What was made at `site`, or is at `path` inside of that.
    Made { site: Site, path: Vec<Step>, ty: Type, age: Age },
    /// One object that was taken out of those that `of` stands for.
    Focus { site: Site, of: Box<Node>, past: bool },
}

impl Site {
    /// The first `part` for objects that are taken out of others.
    pub const FOCUS: usize = 100;

    /// A reference to the last item just appended to a list.
    pub fn last(span: Span) -> Self {
        Self::new(span, 0)
    }

    /// The site of a value.
    pub fn new(span: Span, part: usize) -> Self {
        Self { start: span.start, end: span.end, part }
    }

    /// Whether it is in `span`, and is worked out anew when that is.
    pub fn is_in(&self, span: Span) -> bool {
        let is_all = self.start == span.start && self.end == span.end && self.part < Self::FOCUS;
        span.start <= self.start && self.end <= span.end && !is_all
    }
}

impl Node {
    /// Something new that is made at `site`.
    pub fn made(site: Site, ty: Type) -> Node {
        Node::Made { site, path: Vec::new(), ty: ty.bare().clone(), age: Age::New }
    }

    /// What is one step inside of this one, when nobody knows more than its type.
    pub fn child(&self, step: &Step, ty: &Type) -> Node {
        let mut child = self.clone();
        match &mut child {
            Node::Given { path, ty: own, .. } | Node::Made { path, ty: own, .. } => {
                path.push(step.clone());
                *own = ty.clone();
            }
            Node::Focus { of, .. } => **of = of.child(step, ty),
        }
        child
    }

    /// Whether it stands for everything in an object of which little is known. Whatever comes out of that
    /// object may be a part of it.
    pub fn is_hidden(&self) -> bool {
        match self {
            Node::Given { path, .. } | Node::Made { path, .. } => {
                path.last() == Some(&Step::Hidden)
            }
            Node::Focus { of, .. } => of.is_hidden(),
        }
    }

    /// The parameter that it came in by.
    pub fn param(&self) -> Option<VarId> {
        match self {
            Node::Given { var, .. } => Some(*var),
            Node::Made { .. } => None,
            Node::Focus { of, .. } => of.param(),
        }
    }

    /// Whether it was taken out at `site` in an earlier turn.
    pub fn is_past_at(&self, site: Site) -> bool {
        match self {
            Node::Focus { site: other, of, past } => *other == site && *past || of.is_past_at(site),
            _ => false,
        }
    }

    /// The type of the object.
    pub fn ty(&self) -> &Type {
        match self {
            Node::Given { ty, .. } | Node::Made { ty, .. } => ty,
            Node::Focus { of, .. } => of.ty(),
        }
    }

    /// Whether it can stand for only one object, as far as its own name tells.
    pub fn is_one(&self) -> bool {
        let is_field = |step: &Step| matches!(step, Step::Field(_));
        match self {
            Node::Given { path, .. } => path.iter().all(is_field),
            Node::Made { path, age, .. } => *age == Age::New && path.iter().all(is_field),
            Node::Focus { past, .. } => !past,
        }
    }

    /// The object that is taken out of this one at `site`.
    pub fn twin(&self, site: Site) -> Node {
        Node::Focus { site, of: Box::new(self.without(site)), past: false }
    }

    /// The same without having been taken out at `site`.
    fn without(&self, site: Site) -> Node {
        match self {
            Node::Focus { site: other, of, past } => match *other == site {
                true => of.without(site),
                false => Node::Focus { site: *other, of: Box::new(of.without(site)), past: *past },
            },
            other => other.clone(),
        }
    }

    /// The same when a turn of a loop is over, whose body has the sites for which `is_in` holds.
    pub fn aged(&self, is_in: &impl Fn(&Site) -> bool) -> Node {
        match self {
            Node::Given { .. } => self.clone(),
            Node::Made { site, age: Age::New, .. } if is_in(site) => self.with_age(Age::Past),
            Node::Made { .. } => self.clone(),
            Node::Focus { site, of, past } => {
                let (of, past) = (Box::new(of.aged(is_in)), *past || is_in(site));
                Node::Focus { site: *site, of, past }
            }
        }
    }

    /// What was made, or what it was taken out of, with another age.
    pub fn with_age(&self, new: Age) -> Node {
        let mut node = self.clone();
        let mut here = &mut node;
        loop {
            match here {
                Node::Focus { of, .. } => here = &mut **of,
                Node::Made { age, .. } => {
                    *age = new;
                    return node;
                }
                Node::Given { .. } => return node,
            }
        }
    }

    /// Where it was made, and when.
    pub fn made_at(&self) -> Option<(Site, Age)> {
        match self {
            Node::Given { .. } => None,
            Node::Made { site, age, .. } => Some((*site, *age)),
            Node::Focus { of, .. } => of.made_at(),
        }
    }

    /// The same when the loop at `span` begins. What it made when it ran before is no part of what it makes
    /// now.
    pub fn before(&self, span: Span) -> Node {
        match self.made_at() {
            Some((site, Age::Past)) if site.is_in(span) => {
                self.with_age(Age::Before(span.start, span.end))
            }
            _ => self.clone(),
        }
    }

    /// The same when the loop at `span` begins a new turn. The loops in it begin again.
    pub fn in_next_turn(&self, span: Span) -> Node {
        let is_inner = |start: usize, end: usize| {
            span.start <= start && end <= span.end && (start, end) != (span.start, span.end)
        };
        match self.made_at() {
            Some((_, Age::Before(start, end))) if is_inner(start, end) => self.with_age(Age::Past),
            _ => self.clone(),
        }
    }

    /// The same with one of the places where it was taken out in earlier turns. Else there would be a
    /// name for every order of these places.
    pub fn settled(self) -> Node {
        let (mut last, mut rest) = (None, self);
        while let Node::Focus { site, of, past: true } = rest {
            last = last.max(Some(site));
            rest = *of;
        }

        // Loops that ran before are not told apart either.
        if let Some((_, Age::Before(..))) = rest.made_at() {
            rest = rest.with_age(Age::Past);
        }
        match last {
            Some(site) => Node::Focus { site, of: Box::new(rest), past: true },
            None => rest,
        }
    }

    /// The same when the whole loop is over.
    pub fn after(&self, is_in: &impl Fn(&Site) -> bool) -> Node {
        match self {
            Node::Focus { site, of, .. } if is_in(site) => of.after(is_in),
            Node::Focus { site, of, past } => {
                Node::Focus { site: *site, of: Box::new(of.after(is_in)), past: *past }
            }
            other => other.aged(is_in),
        }
    }
}
