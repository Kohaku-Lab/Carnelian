//! Expressions for the conversion rules of a crate. Every operand appears exactly once.

use crate::form::plain::Plain;
use crate::form::rust::{Expr, Helper};
use crate::homes::is_object;
use crate::types::Type;

impl Plain<'_> {
    /// A conversion template with one prepared expression, and a source line where needed.
    pub(super) fn converted(&mut self, rust: &str, value: Expr) -> Expr {
        if rust == "{0}" {
            return value;
        }
        if matches!(rust, "{0}.to_owned()" | "{0}.to_vec()" | "{0}.as_str()" | "{0}.as_slice()")
            && crate::form::nicer::Nicer::chosen().texts
        {
            return value.method(&rust[4..rust.len() - 2], vec![]);
        }

        if let Some(function) = rust.strip_suffix("({0})") {
            return Expr::call(function, value);
        }
        let Some((before, after)) = rust.split_once("{0}") else {
            return self.no_rust("a crate conversion without its operand");
        };
        let (open, close) =
            if after.starts_with('.') && !value.is_simple() { ("(", ")") } else { ("", "") };

        let mut parts = vec![Ok(format!("{before}{open}")), Err(value)];
        if let Some((middle, end)) = after.split_once("{line}") {
            self.needs(Helper::Count);
            parts.push(Ok(format!("{close}{middle}")));
            parts.push(Err(self.places.line(self.span)));
            parts.push(Ok(end.to_owned()));
        } else {
            parts.push(Ok(format!("{close}{after}")));
        }
        Expr::Written(parts)
    }

    /// A conversion for each component of one tuple.
    pub(super) fn converted_tuple(
        &mut self,
        value: Expr,
        ty: &Type,
        shapes: &[crate::imports::Shape],
        mut convert: impl FnMut(&mut Self, &crate::imports::Shape, &Type, Expr) -> Expr,
    ) -> Expr {
        let Type::Tuple(types) = ty else { return self.no_rust("a Rust tuple without its types") };
        if types.len() != shapes.len() {
            return self.no_rust("a Rust tuple with different fields");
        }

        let mut pattern = String::from("(");
        let mut values = Vec::new();
        for (at, (shape, ty)) in shapes.iter().zip(types).enumerate() {
            let name = format!("part{at}");
            pattern.push_str(&name);
            pattern.push(',');
            values.push(convert(self, shape, ty, Expr::Name(name)));
        }
        pattern.push(')');

        let tuple = Expr::Tuple(values);
        Expr::Written(vec![
            Ok("match ".into()),
            Err(value),
            Ok(format!(" {{ {pattern} => ")),
            Err(tuple),
            Ok(" }".into()),
        ])
    }
}

/// Whether Rust needs a handle in a collection rather than the data alone.
pub(super) fn has_handle(ty: &Type) -> bool {
    matches!(ty, Type::Rust(_) | Type::List(_) | Type::Set(_) | Type::Dict(..)) && is_object(ty)
}

/// Converts an option, a successful result or the items of an iterator. An identity needs no map.
pub(super) fn mapped(source: Expr, body: Expr) -> Expr {
    if matches!(&body, Expr::Name(name) if name == "one") {
        return source;
    }
    if let Expr::Call { function, args } = &body {
        if matches!(&args[..], [Expr::Name(name)] if name == "one") {
            return source.method("map", vec![Expr::name(function)]);
        }
    }
    let closure = Expr::Closure { params: vec!["one".into()], value: Box::new(body) };
    source.method("map", vec![closure])
}
