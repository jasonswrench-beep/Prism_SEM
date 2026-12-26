//! Changes made on the diagram, written into the model text in place: only the relation that changed is touched, so the
//! comments, order and spacing of everything else stay as they were typed.

use serde::{Deserialize, Serialize};

use super::diagram::EdgeKind;
use super::syntax;
use crate::error::{Error, Result};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Edit {
    Add {
        from: String,
        to: String,
        kind: EdgeKind,
        #[serde(default)]
        modifier: Option<String>,
    },
    Remove { from: String, to: String, kind: EdgeKind },
    /// A label, a number, NA or start(...); none takes the modifier away.
    SetModifier { from: String, to: String, kind: EdgeKind, modifier: Option<String> },
    /// Another kind of arrow between the same two variables.
    SetKind { from: String, to: String, kind: EdgeKind, new: EdgeKind },
    RemoveVariable { name: String },
    Rename { name: String, new: String },
}

type Span = (usize, usize);

#[derive(Debug)]
struct Term {
    span: Span,
    /// Where the variable's name is, after its modifiers.
    var: Span,
    name: String,
}

#[derive(Debug)]
struct Stmt {
    /// Its characters and their places in the text, without comments; a line break it runs over is a space.
    chars: Vec<(usize, char)>,
    op: &'static str,
    lhs: Vec<Term>,
    rhs: Vec<Term>,
    /// Places of the `+` before each term after the first.
    plus: Vec<usize>,
}

fn bad<T>(m: impl Into<String>) -> Result<T> {
    Err(Error::Invalid(m.into()))
}

fn operator(kind: EdgeKind) -> &'static str {
    match kind {
        EdgeKind::Loading => "=~",
        EdgeKind::Composite => "<~",
        EdgeKind::Regression => "~",
        EdgeKind::Covariance => "~~",
    }
}

/// The two sides of an arrow as the text writes them: (left, right).
fn sides<'a>(from: &'a str, to: &'a str, kind: EdgeKind) -> (&'a str, &'a str) {
    match kind {
        EdgeKind::Loading | EdgeKind::Covariance => (from, to),
        EdgeKind::Composite | EdgeKind::Regression => (to, from),
    }
}

fn terms(chars: &[(usize, char)]) -> (Vec<Term>, Vec<usize>) {
    let (mut out, mut plus, mut depth, mut start) = (Vec::new(), Vec::new(), 0i32, 0usize);
    for k in 0..=chars.len() {
        let c = chars.get(k).map(|c| c.1);
        match c {
            Some('(') => depth += 1,
            Some(')') => depth -= 1,
            _ => {}
        }
        if c.is_none() || (c == Some('+') && depth == 0) {
            let part = trim(&chars[start..k]);
            if let (Some(a), Some(b)) = (part.first(), part.last()) {
                let star = part.iter().rposition(|x| x.1 == '*').map_or(0, |i| i + 1);
                let var = trim(&part[star..]);
                let span = |p: &[(usize, char)], b: &(usize, char)| (p.first().map_or(b.0, |x| x.0), p.last().map_or(b.0, |x| x.0 + x.1.len_utf8()));
                out.push(Term { span: (a.0, b.0 + b.1.len_utf8()), var: span(var, b), name: var.iter().map(|x| x.1).collect() });
            }
            if c.is_some() {
                plus.push(chars[k].0);
            }
            start = k + 1;
        }
    }
    (out, plus)
}

fn trim(c: &[(usize, char)]) -> &[(usize, char)] {
    let a = c.iter().position(|x| !x.1.is_whitespace()).unwrap_or(c.len());
    let b = c.iter().rposition(|x| !x.1.is_whitespace()).map_or(a, |i| i + 1);
    &c[a..b.max(a)]
}

/// The statements of a text, joined over lines by the same rules as [`syntax::parse`].
fn scan(text: &str) -> Vec<Stmt> {
    let mut parts: Vec<(bool, Vec<(usize, char)>)> = Vec::new();
    let mut at = 0;
    for raw in text.split_inclusive('\n') {
        let code = raw.split(['#', '!']).next().unwrap_or("");
        let mut offset = 0;
        for (k, part) in code.split(';').enumerate() {
            let chars: Vec<(usize, char)> = part.char_indices().map(|(i, c)| (at + offset + i, if c == '\n' || c == '\r' { ' ' } else { c })).collect();
            let chars = trim(&chars).to_vec();
            if !chars.is_empty() {
                parts.push((k == 0, chars));
            }
            offset += part.len() + 1;
        }
        at += raw.len();
    }
    let mut joined: Vec<Vec<(usize, char)>> = Vec::new();
    for (first, chars) in parts {
        let open = joined.last().and_then(|p| p.last()).is_some_and(|c| matches!(c.1, '+' | '*' | '~' | '(' | ',' | '='));
        if first && !joined.is_empty() && (open || matches!(chars[0].1, '+' | '*')) {
            let last = joined.last_mut().expect("not empty");
            last.push((chars[0].0, ' '));
            last.extend(chars);
        } else {
            joined.push(chars);
        }
    }
    joined
        .into_iter()
        .map(|chars| {
            let s: String = chars.iter().map(|c| c.1).collect();
            let found = ["=~", ":=", "~~", "==", "<~", "~"].into_iter().filter_map(|op| s.find(op).map(|i| (s[..i].chars().count(), op))).min_by_key(|(i, op)| (*i, usize::MAX - op.len()));
            match found {
                Some((i, op)) if !matches!(op, ":=" | "==") => {
                    let (lhs, _) = terms(&chars[..i]);
                    let (rhs, plus) = terms(&chars[i + op.len()..]);
                    Stmt { op, lhs, rhs, plus, chars }
                }
                Some((_, op)) => Stmt { op, lhs: Vec::new(), rhs: Vec::new(), plus: Vec::new(), chars },
                None => Stmt { op: "", lhs: Vec::new(), rhs: Vec::new(), plus: Vec::new(), chars },
            }
        })
        .collect()
}

/// Deletes the spans; a line left with nothing on it goes too.
fn cut(text: &str, mut spans: Vec<Span>) -> String {
    spans.sort_unstable();
    let mut out = String::new();
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let (a, b) = (at, at + line.len());
        at = b;
        let mut kept = String::new();
        let mut from = a;
        for &(s, e) in spans.iter().filter(|(s, e)| *s < b && *e > a) {
            let (s, e) = (s.max(from), e.min(b));
            if s > from {
                kept.push_str(&text[from..s]);
            }
            from = from.max(e);
        }
        let touched = from > a;
        kept.push_str(&text[from..b]);
        if touched {
            if kept.trim().is_empty() {
                continue;
            }
            // No doubled or trailing spaces where a term was.
            let (body, end) = kept.strip_suffix('\n').map_or((kept.as_str(), ""), |b| (b, "\n"));
            let indent = &line[..line.len() - line.trim_start().len()];
            kept = format!("{indent}{}{end}", body.split(' ').filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" "));
        }
        out.push_str(&kept);
    }
    out
}

/// Statements that say several things at once (`y + w ~ x`) are written out one by one when one of them is to change.
fn split_shared(text: &str, touches: &dyn Fn(&Stmt) -> bool) -> String {
    let mut out = text.to_string();
    for s in scan(text).iter().rev().filter(|s| s.lhs.len() > 1 && touches(s)) {
        let rhs: Vec<&str> = s.rhs.iter().map(|t| &text[t.span.0..t.span.1]).collect();
        let lines: Vec<String> = s.lhs.iter().map(|l| format!("{} {} {}", l.name, s.op, rhs.join(" + "))).collect();
        let (a, b) = (s.chars[0].0, s.chars.last().map_or(0, |c| c.0 + c.1.len_utf8()));
        out.replace_range(a..b, &lines.join("\n"));
    }
    out
}

fn matches(s: &Stmt, lhs: &str, rhs: &str, op: &str) -> Vec<usize> {
    if s.op != op || s.lhs.len() != 1 {
        return Vec::new();
    }
    let l = &s.lhs[0].name;
    s.rhs.iter().enumerate().filter(|(_, t)| (l == lhs && t.name == rhs) || (op == "~~" && l == rhs && t.name == lhs)).map(|(k, _)| k).collect()
}

/// The spans to cut so that terms `gone` leave the statement.
fn without(s: &Stmt, gone: &[usize]) -> Vec<Span> {
    if gone.len() == s.rhs.len() {
        // The whole statement, piece by piece, so comments on its lines stay.
        return s.chars.iter().map(|c| (c.0, c.0 + c.1.len_utf8())).collect();
    }
    let mut out = Vec::new();
    let first_kept = (0..s.rhs.len()).find(|k| !gone.contains(k)).unwrap_or(0);
    for &k in gone {
        out.push(s.rhs[k].span);
        // Each term but the first kept one goes with a plus: the one before it, or after it at the front.
        let p = if k > first_kept { k - 1 } else { k };
        if let Some(&p) = s.plus.get(p) {
            out.push((p, p + 1));
        }
    }
    out
}

fn add(text: &str, lhs: &str, op: &'static str, term: &str) -> String {
    let stmts = scan(text);
    if op != "~~" {
        if let Some(end) = stmts.iter().rfind(|s| s.op == op && s.lhs.len() == 1 && s.lhs[0].name == lhs).and_then(|s| s.rhs.last()).map(|t| t.span.1) {
            return format!("{} + {term}{}", &text[..end], &text[end..]);
        }
    }
    // A new line, after the last statement of its kind or of the kinds that usually come before it.
    let rank = |op: &str| ["=~", "<~", "~", "~~"].iter().position(|o| *o == op).unwrap_or(9);
    let line = format!("{lhs} {op} {term}");
    match stmts.iter().rfind(|s| rank(s.op) <= rank(op)).and_then(|s| s.chars.last()) {
        Some(&(at, _)) => {
            let end = text[at..].find('\n').map_or(text.len(), |i| at + i);
            format!("{}\n{line}{}", &text[..end], &text[end..])
        }
        None if text.trim().is_empty() => line,
        None => format!("{line}\n{text}"),
    }
}

fn check_modifier(m: &str) -> Result<()> {
    if m.contains(['\n', ';', '#', '!', '+']) || syntax::parse(&format!("y ~ {m}*x")).is_err() {
        return bad(format!("\"{m}\" can't be used here. Type a label such as a, a number, NA, or start(0.5)."));
    }
    Ok(())
}

pub fn apply(text: &str, edit: &Edit) -> Result<String> {
    if scan(text).iter().any(|s| s.chars.iter().map(|c| c.1).collect::<String>().starts_with("level")) {
        return bad("A two-level model is changed in its syntax, not on the diagram.");
    }
    let out = match edit {
        Edit::Add { from, to, kind, modifier } => {
            let op = operator(*kind);
            let (l, r) = sides(from, to, *kind);
            if from == to {
                return bad("An arrow needs two different variables.");
            }
            let split = split_shared(text, &|s| s.op == op && s.lhs.iter().any(|x| x.name == l || x.name == r));
            if scan(&split).iter().any(|s| !matches(s, l, r, op).is_empty()) {
                return bad(format!("{l} {op} {r} is already in the model."));
            }
            if let Some(m) = modifier {
                check_modifier(m)?;
            }
            add(text, l, op, &modifier.as_ref().map_or(r.to_string(), |m| format!("{m}*{r}")))
        }
        Edit::Remove { from, to, kind } | Edit::SetKind { from, to, kind, .. } => {
            let op = operator(*kind);
            let (l, r) = sides(from, to, *kind);
            let text = split_shared(text, &|s| s.op == op && s.lhs.iter().any(|x| x.name == l || x.name == r));
            let stmts = scan(&text);
            let hit: Vec<(&Stmt, Vec<usize>)> = stmts.iter().map(|s| (s, matches(s, l, r, op))).filter(|(_, m)| !m.is_empty()).collect();
            let Some((s, k)) = hit.first() else { return bad(format!("{l} {op} {r} isn't in the model.")) };
            // Its label or value goes with it to an arrow of another kind.
            let modifier = text[s.rhs[k[0]].span.0..s.rhs[k[0]].var.0].trim().trim_end_matches('*').trim().to_string();
            let rest = cut(&text, hit.iter().flat_map(|(s, m)| without(s, m)).collect());
            match edit {
                Edit::SetKind { new, .. } => return apply(&rest, &Edit::Add { from: from.clone(), to: to.clone(), kind: *new, modifier: Some(modifier).filter(|m| !m.is_empty()) }),
                _ => rest,
            }
        }
        Edit::SetModifier { from, to, kind, modifier } => {
            let op = operator(*kind);
            let (l, r) = sides(from, to, *kind);
            let modifier = modifier.as_deref().map(str::trim).filter(|m| !m.is_empty());
            if let Some(m) = modifier {
                check_modifier(m)?;
            }
            let mut text = split_shared(text, &|s| s.op == op && s.lhs.iter().any(|x| x.name == l || x.name == r));
            let spans: Vec<Span> = scan(&text).iter().flat_map(|s| matches(s, l, r, op).into_iter().map(|k| (s.rhs[k].span.0, s.rhs[k].var.0)).collect::<Vec<_>>()).collect();
            if spans.is_empty() {
                return bad(format!("{l} {op} {r} isn't in the model."));
            }
            for (a, b) in spans.into_iter().rev() {
                text.replace_range(a..b, &modifier.map_or(String::new(), |m| format!("{m}*")));
            }
            text
        }
        Edit::RemoveVariable { name } => {
            let text = split_shared(text, &|s| s.lhs.iter().any(|x| &x.name == name));
            let spans = scan(&text)
                .iter()
                .flat_map(|s| {
                    let gone: Vec<usize> = if s.lhs.iter().any(|x| &x.name == name) { (0..s.rhs.len()).collect() } else { (0..s.rhs.len()).filter(|&k| &s.rhs[k].name == name).collect() };
                    if gone.is_empty() { Vec::new() } else { without(s, &gone) }
                })
                .collect();
            cut(&text, spans)
        }
        Edit::Rename { name, new } => {
            if syntax::parse(&format!("{new} ~ x")).is_err() || new == "1" {
                return bad("Use letters, digits, _ and . in a name, starting with a letter.");
            }
            let stmts = scan(text);
            let all = || stmts.iter().flat_map(|s| s.lhs.iter().chain(&s.rhs));
            if all().any(|t| &t.name == new) {
                return bad(format!("{new} is already in the model."));
            }
            let mut spans: Vec<Span> = all().filter(|t| &t.name == name).map(|t| t.var).collect();
            spans.sort_unstable();
            let mut out = text.to_string();
            for (a, b) in spans.into_iter().rev() {
                out.replace_range(a..b, new);
            }
            out
        }
    };
    if !scan(&out).is_empty() {
        syntax::parse(&out)?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use EdgeKind::*;

    const TEXT: &str = "# Measurement\nvisual =~ w1 + l*w2 + # second\n  w3\nverbal =~ w4 + w5 + w6; speed =~ w7\n\n# Structure\nverbal ~ a*visual   # the key path\nspeed ~ visual + start(0.2)*b*verbal\nw1 ~~ w2\nab := a*b\n";

    fn on(text: &str, e: Edit) -> String {
        apply(text, &e).unwrap()
    }
    fn s(x: &str) -> String {
        x.into()
    }
    fn remove(from: &str, to: &str, kind: EdgeKind) -> Edit {
        Edit::Remove { from: s(from), to: s(to), kind }
    }
    fn new(from: &str, to: &str, kind: EdgeKind) -> Edit {
        Edit::Add { from: s(from), to: s(to), kind, modifier: None }
    }

    #[test]
    fn only_the_changed_relation_is_touched() {
        assert_eq!(on(TEXT, new("speed", "w8", Loading)), TEXT.replace("speed =~ w7", "speed =~ w7 + w8"));
        assert_eq!(on(TEXT, new("visual", "w9", Loading)), TEXT.replace("  w3\n", "  w3 + w9\n"));
        assert_eq!(on(TEXT, new("w1", "w3", Covariance)), TEXT.replace("w1 ~~ w2\n", "w1 ~~ w2\nw1 ~~ w3\n"));
        assert_eq!(on(TEXT, new("speed", "w9", Regression)), TEXT.replace("*verbal\n", "*verbal\nw9 ~ speed\n"));
        assert_eq!(on(TEXT, remove("visual", "w3", Loading)), TEXT.replace("l*w2 + # second\n  w3\n", "l*w2 # second\n"));
        assert_eq!(on(TEXT, remove("visual", "w1", Loading)), TEXT.replace("w1 + l*w2", "l*w2"));
        assert_eq!(on(TEXT, remove("visual", "verbal", Regression)), TEXT.replace("verbal ~ a*visual   # the key path", "# the key path"));
        assert_eq!(on(TEXT, remove("w2", "w1", Covariance)), TEXT.replace("w1 ~~ w2\n", ""));
        assert_eq!(on(TEXT, Edit::SetModifier { from: s("verbal"), to: s("speed"), kind: Regression, modifier: Some(s("0.5")) }), TEXT.replace("start(0.2)*b*verbal", "0.5*verbal"));
        assert_eq!(on(TEXT, Edit::SetModifier { from: s("visual"), to: s("w2"), kind: Loading, modifier: None }), TEXT.replace("l*w2", "w2"));
        assert_eq!(on(TEXT, Edit::Rename { name: s("visual"), new: s("sight") }), TEXT.replace("visual", "sight"));
        assert_eq!(on(TEXT, Edit::SetKind { from: s("visual"), to: s("verbal"), kind: Regression, new: Loading }), TEXT.replace("w3\n", "w3 + a*verbal\n").replace("verbal ~ a*visual   #", "#"));
    }

    #[test]
    fn a_removed_variable_leaves_nothing_behind() {
        let t = on(TEXT, Edit::RemoveVariable { name: s("visual") });
        assert_eq!(t, "# Measurement\n# second\nverbal =~ w4 + w5 + w6; speed =~ w7\n\n# Structure\n# the key path\nspeed ~ start(0.2)*b*verbal\nw1 ~~ w2\nab := a*b\n");
        assert_eq!(on("f =~ x1", Edit::RemoveVariable { name: s("f") }), "");
        assert_eq!(on("y + w ~ x + z", Edit::RemoveVariable { name: s("y") }), "w ~ x + z");
        assert_eq!(on("y + w ~ x + z", remove("x", "w", Regression)), "y ~ x + z\nw ~ z");
        assert_eq!(on("y ~ x + z + v", Edit::RemoveVariable { name: s("x") }), "y ~ z + v");
    }

    #[test]
    fn a_model_can_be_drawn_from_nothing() {
        let mut t = String::new();
        for (a, b, k) in [("m", "y", Regression), ("f", "x1", Loading), ("f", "x2", Loading), ("f", "m", Regression)] {
            t = on(&t, new(a, b, k));
        }
        assert_eq!(t, "f =~ x1 + x2\ny ~ m\nm ~ f");
    }

    #[test]
    fn refusals_say_why() {
        let e = |t: &str, e: Edit| apply(t, &e).unwrap_err().to_string();
        assert!(e(TEXT, new("w2", "w1", Covariance)).contains("already in the model"));
        assert!(e(TEXT, new("w2", "w2", Covariance)).contains("two different"));
        assert!(e(TEXT, remove("w4", "w1", Covariance)).contains("isn't in the model"));
        assert!(e(TEXT, Edit::Rename { name: s("visual"), new: s("w4") }).contains("already"));
        assert!(e("y ~ x", Edit::SetModifier { from: s("x"), to: s("y"), kind: Regression, modifier: Some(s("a b")) }).contains("can't be used"));
        assert!(e("level: 1\ny ~ x\nlevel: 2\ny ~ z", new("x", "z", Regression)).contains("two-level"));
    }
}
