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
}

/// Where in a program something is made. One place can make several things.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Site {
    pub start: usize,
    pub end: usize,
    pub part: usize,
}

/// An object, or several that the check cannot tell apart.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Node {
    /// What came in by a parameter, or is at `path` inside of that.
    Given { var: VarId, path: Vec<Step>, ty: Type },
    /// What was made at `site`, or is at `path` inside of that.
    Made { site: Site, path: Vec<Step>, ty: Type, old: bool },
    /// One object that was taken out of those that `of` stands for.
    Focus { site: Site, of: Box<Node>, past: bool },
}

impl Site {
    /// The first `part` for objects that are taken out of others.
    pub const FOCUS: usize = 100;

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
        Node::Made { site, path: Vec::new(), ty: ty.bare().clone(), old: false }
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
            Node::Made { path, old, .. } => !old && path.iter().all(is_field),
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
            Node::Made { site, path, ty, old } => {
                let old = *old || is_in(site);
                Node::Made { site: *site, path: path.clone(), ty: ty.clone(), old }
            }
            Node::Focus { site, of, past } => {
                let (of, past) = (Box::new(of.aged(is_in)), *past || is_in(site));
                Node::Focus { site: *site, of, past }
            }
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
