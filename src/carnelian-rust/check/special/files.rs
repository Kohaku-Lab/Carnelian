//! Files, which `with open(path) as file:` opens and closes.

use crate::check::checker::Checker;
use crate::check::crates::{Called, Written};
use crate::imports::{Open, Receiver, Shape, Signature, PATH_LIKE};
use crate::program::{Expr, ExprKind, FileCall, RustCall, RustName};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::{Chosen, Type};

/// An open file.
const FILE: &str = "std::fs::File";
/// What reads a file.
const READER: &str = "std::io::BufReader";
/// What writes a file.
const WRITER: &str = "std::io::BufWriter";
/// The trait of everything that can be written to.
const WRITE: &str = "std::io::Write";
/// The error of everything that reads or writes.
const IO_ERROR: &str = "std::io::Error";

impl Checker {
    /// `open(path, mode)` behind a `with`.
    pub fn opened(&mut self, written: Written) -> (ExprKind, Type) {
        let (args, call) = (written.args, plain_call(written.call));
        let is_taken = self.taken.contains_key("open") || self.heads.contains_key("open");
        if is_taken || self.meaning("open").is_some() {
            return self.call(&call, written.wanted);
        }

        let Some(what) = self.mode_of(args, call.span) else {
            return self.not_called(args);
        };
        let of = if what == FileCall::Open { READER } else { WRITER };
        let traits = vec![PATH_LIKE.to_owned()];
        let signature = Signature {
            open: vec![Open { name: "P".to_owned(), traits, equalities: Vec::new() }],
            params: vec![("path".to_owned(), Shape::Open("P".to_owned()))],
            raises: Some(IO_ERROR.to_owned()),
            ..signature(None, of_a_file(of))
        };

        let (path, known) = (RustName::OfFile(what), Chosen::new());
        let called = Called { path, name: "open", of: None, known };
        let written = Written { args: &args[..1], brackets: None, wanted: None, call: &call };
        self.call_rust(called, &Ok(signature), written)
    }

    /// How the arguments of `open` say that a file is opened. Says what is wrong with them.
    fn mode_of(&mut self, args: &[tree::Arg], span: Span) -> Option<FileCall> {
        let mut what = FileCall::Open;
        let mut is_right = args.first().is_some_and(|arg| arg.name.is_none());

        for (at, arg) in args.iter().enumerate().skip(1) {
            let name = arg.name.as_ref().map(|name| name.text.as_str());
            let text = match &arg.value.kind {
                tree::ExprKind::Text(text) => text.as_str(),
                _ => "",
            };
            match (at, name, text) {
                (1, None, "r") | (_, Some("mode"), "r") => {}
                (1, None, "w") | (_, Some("mode"), "w") => what = FileCall::Create,
                (1, None, "a") | (_, Some("mode"), "a") => what = FileCall::Append,
                (_, Some("encoding"), "utf-8") => {}

                (1, None, mode) | (_, Some("mode"), mode) if mode.ends_with('b') => {
                    let message = "`open` is for text, and this asks for bytes".to_owned();
                    let write = "read_bytes(path)".to_owned();
                    self.wrong_type(arg.value.span, message, "bytes come as a whole", write);
                    return None;
                }
                _ => is_right = false,
            }
        }

        if !is_right {
            let message = "`open` takes a path, and \"r\", \"w\" or \"a\"".to_owned();
            self.wrong_type(span, message, "how it is written", "open(path, \"w\")".to_owned());
        }
        is_right.then_some(what)
    }

    /// What a method means that the language gives to files.
    pub fn file_call(&self, ty: &Type, name: &str) -> Option<FileCall> {
        let Type::Rust(one) = ty else {
            return None;
        };
        match (one.path.as_str(), name) {
            (READER, "read") => Some(FileCall::Read),
            (WRITER, "write") => Some(FileCall::Write),
            _ => None,
        }
    }

    /// Says what is wrong with a method that files of Python have, and this one has not.
    pub fn is_no_way_for(&mut self, ty: &Type, name: &tree::Name) -> bool {
        let Type::Rust(one) = ty else {
            return false;
        };

        let (message, means, write) = match (one.path.as_str(), name.text.as_str()) {
            (READER, "write") => {
                ("this file is open to be read", "open it to be written", "open(path, \"w\")")
            }
            (WRITER, "read") => {
                ("this file is open to be written", "open it to be read", "open(path)")
            }

            (READER | WRITER, "close") => {
                ("a `with` closes its file", "end its lines before", "with open(path) as file:")
            }
            (READER, "readline" | "readlines") => {
                ("a file gives its lines to a loop", "go through it", "for line in file:")
            }
            _ => return false,
        };

        self.wrong_type(name.span, message.to_owned(), means, write.to_owned());
        true
    }

    /// `file.read()` or `file.write(text)`.
    pub fn call_on_file(&mut self, of: Expr, what: FileCall, how: Written) -> (ExprKind, Type) {
        let (name, params, gives) = match what {
            FileCall::Write => ("write", vec![("text".to_owned(), Shape::Text)], Shape::Nothing),
            _ => ("read", Vec::new(), Shape::OwnText),
        };
        let raises = Some(IO_ERROR.to_owned());
        let signature = Signature { params, raises, ..signature(Some(Receiver::Changes), gives) };

        let (path, known) = (RustName::OfFile(what), Chosen::new());
        self.call_rust(Called { path, name, of: Some(of), known }, &Ok(signature), how)
    }

    /// Whether a value is a file whose lines can be gone through.
    pub fn is_reader(&self, ty: &Type) -> bool {
        matches!(ty, Type::Rust(one) if one.path == READER)
    }

    /// The lines of a file, which changes with each of them. `source` is how the program writes it.
    pub fn lines_of(&mut self, of: Expr, source: &tree::Expr) -> Expr {
        let (root, span) = (of.root(), of.span);
        let gives = Shape::Type("std::io::Lines".to_owned(), vec![of_a_file(READER)]);
        let signature = signature(Some(Receiver::Changes), gives);

        let (path, known) = (RustName::OfFile(FileCall::Lines), Chosen::new());
        let called = Called { path, name: "for", of: Some(of), known };
        let call = lines_call(source);
        let written = Written { args: &[], brackets: None, wanted: None, call: &call };
        let (mut kind, ty) = self.call_rust(called, &Ok(signature), written);

        // Nobody else reads from it as long as the loop does.
        if let ExprKind::Rust(call) = &mut kind {
            call.looks_into.extend(root);
        }
        Expr { kind, ty, span }
    }

    /// Whether something may still have to be written when a value of this type ends.
    pub fn ends_with_writing(&self, ty: &Type) -> bool {
        matches!(ty, Type::Rust(_)) && self.has_rust_trait(ty, WRITE)
    }

    /// The end of a value from Rust, which the program writes as `said`.
    pub fn ended(&mut self, of: Expr, said: &str, span: Span) -> (ExprKind, Type) {
        let raises = self.ends_with_writing(&of.ty);
        let what = if raises { FileCall::Close } else { FileCall::Drop };
        let (ty, at) = (of.ty.clone(), of.span);
        let of = Expr { kind: ExprKind::Give(Box::new(of)), ty, span: at };

        let kind = ExprKind::Rust(Box::new(RustCall {
            is_async: false,
            must_use: None,
            name: RustName::OfFile(what),
            of: Some(of),
            args: Vec::new(),
            takes: Vec::new(),
            gives: Shape::Nothing,
            raises,
            types: Vec::new(),

            looks_into: Vec::new(),
            temporary: None,
        }));

        match raises {
            true => {
                let made = Expr { kind, ty: Type::None, span };
                self.handled(made, &["IoError".to_owned()], said)
            }
            false => (kind, Type::None),
        }
    }

    /// Takes away what was already said about a line whose `or raise` is read twice. `found` is how much there
    /// was before the second time.
    pub fn only_new(&mut self, found: usize) {
        for one in self.found.split_off(found) {
            if !self.found.contains(&one) {
                self.found.push(one);
            }
        }
    }
}

/// A function that takes nothing.
fn signature(receiver: Option<Receiver>, gives: Shape) -> Signature {
    Signature {
        is_async: false,
        must_use: None,
        receiver,
        generics: Vec::new(),
        open: Vec::new(),
        params: Vec::new(),
        gives,
        raises: None,
        lends: Vec::new(),
        lends_itself: false,
    }
}

/// `of[File]`.
fn of_a_file(of: &str) -> Shape {
    Shape::Type(of.to_owned(), vec![Shape::Type(FILE.to_owned(), Vec::new())])
}

/// A call of `open` as the program writes it.
fn plain_call(call: &tree::Expr) -> tree::Expr {
    let tree::ExprKind::Call { callee, args } = &call.kind else {
        return call.clone();
    };
    let callee = tree::Expr { kind: tree::ExprKind::Name("open".to_owned()), span: callee.span };
    let kind = tree::ExprKind::Call { callee: Box::new(callee), args: args.clone() };
    tree::Expr { kind, span: call.span }
}

/// `file.lines()`, where a loop goes through `file` or `file or raise`.
fn lines_call(source: &tree::Expr) -> tree::Expr {
    let (of, span) = match &source.kind {
        tree::ExprKind::Rescue { value, .. } => (value.clone(), source.span),
        _ => (Box::new(source.clone()), source.span),
    };
    let name = tree::Name { text: "lines".to_owned(), span };
    let callee = tree::Expr { kind: tree::ExprKind::Attribute { of, name }, span };
    let kind = tree::ExprKind::Call { callee: Box::new(callee), args: Vec::new() };
    tree::Expr { kind, span }
}
