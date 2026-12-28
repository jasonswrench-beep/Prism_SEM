//! Path diagrams (checklist C3): the structure of a model text as nodes and edges, an automatic layered layout, and the
//! diagram drawn as an APA figure (SVG) with estimates on the arrows and alternative text that describes it.
//!
//! The model text stays the source of truth. Statements a diagram doesn't draw (defined parameters, constraints,
//! intercepts, variances) are returned as `extras`, so an editor can rebuild the text from the diagram without losing
//! them.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

use super::syntax::{self, Expr, Modifier, Op, Statement, Term};
use crate::error::Result;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NodeKind {
    Observed,
    Latent,
    Composite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EdgeKind {
    /// Latent → indicator (`=~`).
    Loading,
    /// Indicator → composite (`<~`).
    Composite,
    /// Predictor → outcome (`~`).
    Regression,
    /// Two-headed (`~~`).
    Covariance,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub name: String,
    pub kind: NodeKind,
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Edge {
    pub from: String,
    pub to: String,
    pub kind: EdgeKind,
    /// The modifier as written before the variable ("a", "1", "NA", "start(0.5)", "c(a, b)"), if any.
    #[serde(default)]
    pub modifier: Option<String>,
    /// The level the relation is written under in a two-level model ("within", "between"); the screen's Relations
    /// list shows it, since the same relation can appear at both levels (PS-151).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<String>,
}

impl Edge {
    /// The parameter as the results name it: "visual =~ x1", "y ~ x", "a ~~ b".
    pub fn param(&self) -> String {
        match self.kind {
            EdgeKind::Loading => format!("{} =~ {}", self.from, self.to),
            EdgeKind::Composite => format!("{} <~ {}", self.to, self.from),
            EdgeKind::Regression => format!("{} ~ {}", self.to, self.from),
            EdgeKind::Covariance => format!("{} ~~ {}", self.from, self.to),
        }
    }

    /// Whether this is a covariance fixed at 0. A figure shows it as any reader expects: by drawing no arrow.
    pub fn absent(&self) -> bool {
        self.kind == EdgeKind::Covariance && self.modifier.as_deref().is_some_and(|m| m.trim().parse() == Ok(0.0))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Diagram {
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    /// Statements the diagram doesn't draw, as text lines.
    pub extras: Vec<String>,
}

fn show_modifier(m: &Modifier) -> String {
    match m {
        Modifier::Fixed(v) => crate::model::format_code(*v),
        Modifier::Label(l) => l.clone(),
        Modifier::Free => "NA".into(),
        Modifier::Start(v) => format!("start({})", crate::model::format_code(*v)),
        Modifier::Groups(v) => format!("c({})", v.iter().map(show_modifier).collect::<Vec<_>>().join(", ")),
    }
}

fn show_term(t: &Term) -> String {
    let mut s = String::new();
    for m in &t.modifiers {
        s += &show_modifier(m);
        s.push('*');
    }
    s + &t.var
}

fn show_expr(e: &Expr) -> String {
    super::show(e)
}

/// The diagram of a model text (positions zero until laid out).
pub fn structure(text: &str) -> Result<Diagram> {
    let statements = syntax::parse(text)?;
    let mut d = Diagram::default();
    let add = |d: &mut Diagram, name: &str, kind: NodeKind| {
        if let Some(n) = d.nodes.iter_mut().find(|n| n.name == name) {
            if kind != NodeKind::Observed {
                n.kind = kind;
            }
        } else {
            d.nodes.push(Node { name: name.to_string(), kind, x: 0.0, y: 0.0 });
        }
    };
    // Latent and composite names first, so they are known before their indicators.
    for s in &statements {
        if let Statement::Relation { lhs, op: op @ (Op::Measured | Op::Composite), .. } = s {
            add(&mut d, lhs, if *op == Op::Measured { NodeKind::Latent } else { NodeKind::Composite });
        }
    }
    let mut level: Option<String> = None;
    for s in &statements {
        match s {
            Statement::Relation { lhs, op, rhs } => {
                let modifier = (!rhs.modifiers.is_empty()).then(|| rhs.modifiers.iter().map(show_modifier).collect::<Vec<_>>().join("*"));
                match op {
                    Op::Measured => {
                        add(&mut d, &rhs.var, NodeKind::Observed);
                        d.edges.push(Edge { from: lhs.clone(), to: rhs.var.clone(), kind: EdgeKind::Loading, modifier, level: level.clone() });
                    }
                    Op::Composite => {
                        add(&mut d, &rhs.var, NodeKind::Observed);
                        d.edges.push(Edge { from: rhs.var.clone(), to: lhs.clone(), kind: EdgeKind::Composite, modifier, level: level.clone() });
                    }
                    Op::Regression if rhs.var == "1" => d.extras.push(format!("{lhs} ~ {}", show_term(rhs))),
                    Op::Regression => {
                        add(&mut d, lhs, NodeKind::Observed);
                        add(&mut d, &rhs.var, NodeKind::Observed);
                        d.edges.push(Edge { from: rhs.var.clone(), to: lhs.clone(), kind: EdgeKind::Regression, modifier, level: level.clone() });
                    }
                    Op::Covariance if *lhs == rhs.var => d.extras.push(format!("{lhs} ~~ {}", show_term(rhs))),
                    Op::Covariance => {
                        add(&mut d, lhs, NodeKind::Observed);
                        add(&mut d, &rhs.var, NodeKind::Observed);
                        d.edges.push(Edge { from: lhs.clone(), to: rhs.var.clone(), kind: EdgeKind::Covariance, modifier, level: level.clone() });
                    }
                }
            }
            Statement::Defined { name, expr } => d.extras.push(format!("{name} := {}", show_expr(expr))),
            Statement::Equal { lhs, rhs } => d.extras.push(format!("{} == {}", show_expr(lhs), show_expr(rhs))),
            Statement::Level(l) => {
                level = Some(if *l == 1 { "within" } else { "between" }.to_string());
                d.extras.push(format!("level: {l}"));
            }
        }
    }
    Ok(d)
}

pub const OBS_W: f64 = 76.0;
pub const OBS_H: f64 = 36.0;
pub const LAT_W: f64 = 104.0;
pub const LAT_H: f64 = 60.0;

/// A node's box, wide enough for its name (about 7.5 px a character at 13 px, with more room at an ellipse's ends). The
/// diagram editor uses the same rule (`size` in app/ui/src/diagram.ts), so an exported figure matches the screen.
pub fn size(kind: NodeKind, name: &str) -> (f64, f64) {
    let text = (name.chars().count() as f64 * 8.0).ceil();
    match kind {
        NodeKind::Observed => (OBS_W.max(text + 20.0), OBS_H),
        _ => (LAT_W.max(text + 36.0), LAT_H),
    }
}

/// Places the nodes that `fixed` doesn't: a confirmatory model as a row of factors with their indicators below; a
/// structural model left to right by the longest chain of paths leading to each variable, with the indicators of the
/// first column to its left, of the last to its right, and of the others below. Factors measured by the very same
/// variables, as those of a growth model are, stand together facing them.
pub fn layout(d: &mut Diagram, fixed: &BTreeMap<String, [f64; 2]>) {
    let is_indicator = |d: &Diagram, n: &str| d.edges.iter().any(|e| (e.kind == EdgeKind::Loading && e.to == n) || (e.kind == EdgeKind::Composite && e.from == n));
    let structural: Vec<String> = d.nodes.iter().filter(|n| !is_indicator(d, &n.name)).map(|n| n.name.clone()).collect();
    let flows: Vec<(String, String)> = d.edges.iter().filter(|e| e.kind == EdgeKind::Regression).map(|e| (e.from.clone(), e.to.clone())).collect();
    let mut level: BTreeMap<String, usize> = structural.iter().map(|n| (n.clone(), 0)).collect();
    for _ in 0..structural.len() {
        for (a, b) in &flows {
            if let (Some(&la), Some(&lb)) = (level.get(a), level.get(b)) {
                if lb < la + 1 {
                    level.insert(b.clone(), la + 1);
                }
            }
        }
    }
    let levels = level.values().copied().max().map_or(0, |m| m + 1);
    let indicators_of = |d: &Diagram, n: &str| -> Vec<String> {
        d.edges.iter().filter_map(|e| match e.kind {
            EdgeKind::Loading if e.from == n => Some(e.to.clone()),
            EdgeKind::Composite if e.to == n => Some(e.from.clone()),
            _ => None,
        }).collect()
    };
    // Factors that share all of their indicators, found by the first of them. Indicators that are factors themselves
    // need room for their own.
    let sharing = |d: &Diagram, n: &str| -> Vec<String> {
        let set = |n: &str| {
            let mut v = indicators_of(d, n);
            v.sort();
            v
        };
        let own = set(n);
        if own.len() < 2 || own.iter().any(|i| !indicators_of(d, i).is_empty()) {
            return vec![n.to_string()];
        }
        structural.iter().filter(|m| level[*m] == level[n] && set(m) == own).cloned().collect()
    };
    let shared = structural.iter().map(|n| sharing(d, n).len()).max().unwrap_or(1);
    // Names longer than the usual box spread the columns and rows.
    let widest = |kinds: fn(NodeKind) -> bool, least: f64| d.nodes.iter().filter(|n| kinds(n.kind)).map(|n| size(n.kind, &n.name).0).fold(least, f64::max);
    let obs_w = widest(|k| k == NodeKind::Observed, OBS_W);
    let lat_w = widest(|k| k != NodeKind::Observed, LAT_W);
    let mut pos: BTreeMap<String, [f64; 2]> = BTreeMap::new();
    if levels <= 1 {
        // A row of factors with their indicators beneath, as trees (a higher-order factor above its factors).
        fn place(d: &Diagram, n: &str, left: f64, y: f64, pos: &mut BTreeMap<String, [f64; 2]>, depth: usize, widths: (f64, f64)) -> f64 {
            let kids: Vec<String> = d
                .edges
                .iter()
                .filter_map(|e| match e.kind {
                    EdgeKind::Loading if e.from == n => Some(e.to.clone()),
                    EdgeKind::Composite if e.to == n => Some(e.from.clone()),
                    _ => None,
                })
                .collect();
            let leaf = widths.0 + 16.0;
            if kids.is_empty() || depth > 6 {
                pos.entry(n.to_string()).or_insert([left + leaf / 2.0, y]);
                return leaf;
            }
            let mut x = left;
            for k in &kids {
                if !pos.contains_key(k) {
                    x += place(d, k, x, y + 160.0, pos, depth + 1, widths);
                }
            }
            let width = (x - left).max(widths.1 + 20.0);
            pos.entry(n.to_string()).or_insert([left + width / 2.0, y]);
            width + 30.0
        }
        let mut x = 40.0;
        let mut below: Vec<(f64, f64, &String)> = Vec::new();
        for n in &structural {
            if pos.contains_key(n) {
                continue;
            }
            let together = sharing(d, n);
            let items = indicators_of(d, n);
            if together.len() > 1 && !items.iter().any(|i| pos.contains_key(i)) {
                let (leaf, step) = (obs_w + 16.0, lat_w + 60.0);
                let (row, tops) = (items.len() as f64 * leaf, together.len() as f64 * step);
                let mid = x + row.max(tops) / 2.0;
                let from = |k: usize, of: usize, by: f64| (k as f64 - (of as f64 - 1.0) / 2.0) * by;
                // Far enough below for an arrow to reach its own box without crossing the one beside it.
                let away = (tops - step + row - leaf) / 2.0;
                let y = 70.0 + (away * (OBS_H / 2.0) / (leaf - obs_w / 2.0 - 8.0)).max(190.0);
                for (k, f) in together.iter().enumerate() {
                    pos.insert(f.clone(), [mid + from(k, together.len(), step), 70.0]);
                }
                for (k, i) in items.iter().enumerate() {
                    pos.insert(i.clone(), [mid + from(k, items.len(), leaf), y]);
                }
                x += row.max(tops) + 30.0;
                continue;
            }
            // A factor whose items all belong to an earlier one (a bifactor model) goes under them.
            let at: Vec<[f64; 2]> = indicators_of(d, n).iter().map_while(|i| pos.get(i).copied()).collect();
            if !at.is_empty() && at.len() == indicators_of(d, n).len() {
                below.push((at.iter().map(|p| p[0]).sum::<f64>() / at.len() as f64, at.iter().map(|p| p[1]).fold(f64::MIN, f64::max) + 160.0, n));
            } else {
                x += place(d, n, x, 70.0, &mut pos, 0, (obs_w, lat_w));
            }
        }
        below.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut least = f64::MIN;
        for (x, y, n) in below {
            let x = x.max(least);
            pos.insert(n.clone(), [x, y]);
            least = x + lat_w + 20.0;
        }
    } else {
        // The first and last columns stack their factors with the indicators on the outer side; factors in middle
        // columns sit above that, with their indicators in a row above them, clear of paths that skip a column.
        let row = structural.iter().filter(|n| level[*n] > 0 && level[*n] + 1 < levels).map(|n| indicators_of(d, n).len()).max().unwrap_or(0) as f64 * (obs_w + 12.0);
        // Wide enough for a row of indicators to clear the next column, or the next row.
        let spread = lat_w + 56.0;
        let aside = if structural.iter().any(|n| level[n] > 0 && level[n] + 1 < levels && sharing(d, n).len() > 1) { (shared as f64 - 1.0) * spread / 2.0 } else { 0.0 };
        let gap = (240.0 + lat_w - LAT_W).max(if levels > 3 { row + 20.0 } else { row / 2.0 + lat_w / 2.0 + 10.0 }) + aside;
        let col_x = |l: usize| 230.0 + (obs_w - OBS_W) + l as f64 * gap;
        let mut y_next: Vec<f64> = (0..levels).map(|l| if l == 0 || l + 1 == levels { 230.0 } else { 150.0 }).collect();
        for n in &structural {
            if pos.contains_key(n) {
                continue;
            }
            let l = level[n];
            let ind = indicators_of(d, n);
            let middle = l > 0 && l + 1 < levels;
            let together = sharing(d, n);
            let from = |k: usize, of: usize, by: f64| (k as f64 - (of as f64 - 1.0) / 2.0) * by;
            if together.len() > 1 && !ind.iter().any(|i| pos.contains_key(i)) {
                let m = together.len();
                if middle {
                    // Down a stair, so that no factor stands between another and their indicators.
                    let cy = y_next[l];
                    for (k, f) in together.iter().enumerate() {
                        pos.insert(f.clone(), [col_x(l) + from(k, m, spread), cy + k as f64 * 110.0]);
                    }
                    for (k, i) in ind.iter().enumerate() {
                        pos.insert(i.clone(), [col_x(l) + from(k, ind.len(), obs_w + 12.0), cy - LAT_H / 2.0 - 140.0]);
                    }
                    y_next[l] = cy + 300.0 + (m as f64 - 1.0) * 110.0;
                    continue;
                }
                let (row, step) = (OBS_H + 28.0, LAT_H + 90.0);
                let (items, factors) = (ind.len() as f64 * row, m as f64 * step);
                let block = items.max(factors);
                let cy = y_next[l] + block / 2.0;
                // Far enough to the side for an arrow to reach its own box without crossing the one above or below.
                let away = (items - row + factors - step) / 2.0;
                let side = if l == 0 { -1.0 } else { 1.0 } * (away * (obs_w / 2.0) / (row - OBS_H / 2.0 - 6.0)).max(200.0 + (obs_w - OBS_W + lat_w - LAT_W) / 2.0);
                for (k, f) in together.iter().enumerate() {
                    pos.insert(f.clone(), [col_x(l), cy + from(k, m, step)]);
                }
                for (k, i) in ind.iter().enumerate() {
                    pos.insert(i.clone(), [col_x(l) + side, cy + from(k, ind.len(), row)]);
                }
                y_next[l] += block + 50.0;
                continue;
            }
            if middle {
                let cy = y_next[l];
                pos.insert(n.clone(), [col_x(l), cy]);
                let w = ind.len() as f64 * (obs_w + 12.0);
                for (k, i) in ind.iter().enumerate() {
                    pos.entry(i.clone()).or_insert([col_x(l) - w / 2.0 + (obs_w + 12.0) * (k as f64 + 0.5), cy - LAT_H / 2.0 - 75.0]);
                }
                y_next[l] = cy + 300.0;
            } else {
                let block = (ind.len() as f64 * (OBS_H + 12.0)).max(LAT_H + 40.0);
                let y0 = y_next[l];
                pos.insert(n.clone(), [col_x(l), y0 + block / 2.0]);
                let side = if l == 0 { -1.0 } else { 1.0 };
                for (k, i) in ind.iter().enumerate() {
                    pos.entry(i.clone()).or_insert([col_x(l) + side * (140.0 + (obs_w - OBS_W + lat_w - LAT_W) / 2.0), y0 + (OBS_H + 12.0) * (k as f64 + 0.5)]);
                }
                y_next[l] = y0 + block + 50.0;
            }
        }
        // What leads to such factors, and what they lead to, stands level with them.
        if shared > 1 {
            let own: Vec<Vec<&String>> = (0..levels).map(|l| structural.iter().filter(|n| level[*n] == l).collect()).collect();
            let middle: Vec<f64> = own
                .iter()
                .map(|names| {
                    let y: Vec<f64> = names.iter().map(|n| pos[*n][1]).collect();
                    (y.iter().copied().fold(f64::MAX, f64::min) + y.iter().copied().fold(f64::MIN, f64::max)) / 2.0
                })
                .collect();
            let to = middle.iter().copied().fold(f64::MIN, f64::max);
            for (names, middle) in own.iter().zip(&middle) {
                let mut moved: Vec<String> = names.iter().map(|n| n.to_string()).chain(names.iter().flat_map(|n| indicators_of(d, n))).collect();
                moved.sort();
                moved.dedup();
                for n in moved {
                    if let Some(p) = pos.get_mut(&n) {
                        p[1] += to - middle;
                    }
                }
            }
        }
    }
    // Anything left (an indicator of nothing in the structure) goes along the bottom.
    let bottom = pos.values().map(|p| p[1]).fold(0.0, f64::max) + 90.0;
    let mut x = 60.0;
    for n in &mut d.nodes {
        if let Some(p) = fixed.get(&n.name) {
            n.x = p[0];
            n.y = p[1];
        } else if let Some(p) = pos.get(&n.name) {
            n.x = p[0];
            n.y = p[1];
        } else {
            n.x = x;
            n.y = bottom;
            x += obs_w + 20.0;
        }
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Where the line from a node's center toward (tx, ty) leaves its outline.
fn boundary(n: &Node, tx: f64, ty: f64) -> (f64, f64) {
    let (dx, dy) = (tx - n.x, ty - n.y);
    let (w, h) = size(n.kind, &n.name);
    let t = match n.kind {
        NodeKind::Observed => {
            let sx = if dx.abs() > 1e-9 { (w / 2.0) / dx.abs() } else { f64::INFINITY };
            let sy = if dy.abs() > 1e-9 { (h / 2.0) / dy.abs() } else { f64::INFINITY };
            sx.min(sy)
        }
        _ => {
            let (a, b) = (w / 2.0, h / 2.0);
            1.0 / ((dx / a).powi(2) + (dy / b).powi(2)).sqrt()
        }
    };
    let t = t.min(1.0);
    (n.x + dx * t, n.y + dy * t)
}

const FONT: &str = "Arial, Helvetica, 'Liberation Sans', sans-serif";

/// How far a covariance curve bows: a quarter of the distance, plus enough to clear the nodes' own extent in the
/// direction it bows (so two stacked boxes get a visible curve beside them).
fn bow(a: &Node, b: &Node, px: f64, py: f64, len: f64) -> f64 {
    let ext = |n: &Node| {
        let (w, h) = size(n.kind, &n.name);
        px.abs() * w / 2.0 + py.abs() * h / 2.0
    };
    0.25 * len + 25.0 + ext(a).max(ext(b))
}

type Point = (f64, f64);

/// The line of an arrow, and where its label goes. The diagram editor draws the same ones (`routes` in
/// app/ui/src/diagram.ts).
#[derive(Debug, Clone, PartialEq)]
pub struct Route {
    pub from: Point,
    /// The control point of a covariance's curve.
    pub bend: Option<Point>,
    pub to: Point,
    pub label: Point,
}

impl Route {
    fn at(&self, t: f64) -> Point {
        let u = 1.0 - t;
        match self.bend {
            Some(c) => (u * u * self.from.0 + 2.0 * u * t * c.0 + t * t * self.to.0, u * u * self.from.1 + 2.0 * u * t * c.1 + t * t * self.to.1),
            None => (u * self.from.0 + t * self.to.0, u * self.from.1 + t * self.to.1),
        }
    }

    /// The line as straight pieces.
    fn pieces(&self) -> Vec<(Point, Point)> {
        let n = if self.bend.is_some() { 12 } else { 1 };
        (0..n).map(|k| (self.at(f64::from(k) / f64::from(n)), self.at(f64::from(k + 1) / f64::from(n)))).collect()
    }
}

fn cross(a: (Point, Point), b: (Point, Point)) -> bool {
    let turn = |p: Point, q: Point, r: Point| (q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0);
    turn(a.0, a.1, b.0) * turn(a.0, a.1, b.1) < 0.0 && turn(b.0, b.1, a.0) * turn(b.0, b.1, a.1) < 0.0
}

/// A box by its middle and its size.
type Area = (Point, f64, f64);

fn overlap(a: Area, b: Area) -> bool {
    (a.0 .0 - b.0 .0).abs() < (a.1 + b.1) / 2.0 && (a.0 .1 - b.0 .1).abs() < (a.2 + b.2) / 2.0
}

/// Whether a straight piece passes through a box.
fn through((p, q): (Point, Point), (m, w, h): Area) -> bool {
    let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
    for (p, d, m, half) in [(p.0, q.0 - p.0, m.0, w / 2.0), (p.1, q.1 - p.1, m.1, h / 2.0)] {
        if d.abs() < 1e-9 {
            if (p - m).abs() >= half {
                return false;
            }
        } else {
            let (a, b) = ((m - half - p) / d, (m + half - p) / d);
            t0 = t0.max(a.min(b));
            t1 = t1.min(a.max(b));
        }
    }
    t0 < t1
}

/// The size of a label's box.
fn label_size(label: &str) -> (f64, f64) {
    (8.0 * label.chars().count() as f64 + 8.0, 18.0)
}

/// Where along its line a label may go, best first.
const PLACES: [f64; 9] = [0.5, 0.42, 0.58, 0.34, 0.66, 0.26, 0.74, 0.2, 0.8];

/// The lines of these arrows, in the same order; None for one without both its ends. A covariance bows away from the
/// middle of the diagram, or to the other side when it meets fewer arrows there. A label stands in the middle of its
/// arrow, or as near to it as leaves every number to be read.
pub fn routes(nodes: &[Node], edges: &[(&Edge, &str)]) -> Vec<Option<Route>> {
    let area = |n: &Node| {
        let (w, h) = size(n.kind, &n.name);
        ((n.x, n.y), w, h)
    };
    let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for (m, w, h) in nodes.iter().map(area) {
        (x0, x1) = (x0.min(m.0 - w / 2.0), x1.max(m.0 + w / 2.0));
        (y0, y1) = (y0.min(m.1 - h / 2.0), y1.max(m.1 + h / 2.0));
    }
    let node = |name: &str| nodes.iter().find(|n| n.name == name);
    let ends: Vec<Option<(&Node, &Node)>> = edges.iter().map(|(e, _)| node(&e.from).zip(node(&e.to))).collect();
    let straight = |a: &Node, b: &Node| Route { from: boundary(a, b.x, b.y), bend: None, to: boundary(b, a.x, a.y), label: (0.0, 0.0) };
    let lines: Vec<(Point, Point)> = edges.iter().zip(&ends).filter(|(e, _)| e.0.kind != EdgeKind::Covariance).filter_map(|(_, n)| n.map(|(a, b)| straight(a, b))).map(|r| (r.from, r.to)).collect();
    let mut out: Vec<Option<Route>> = edges
        .iter()
        .zip(&ends)
        .map(|((e, _), n)| {
            let (a, b) = (*n)?;
            if e.kind != EdgeKind::Covariance {
                return Some(straight(a, b));
            }
            let (mx, my) = ((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let len = (dx * dx + dy * dy).sqrt().max(1e-9);
            let (nx, ny) = (-dy / len, dx / len);
            let bow = bow(a, b, nx, ny, len);
            let out = if nx * (mx - (x0 + x1) / 2.0) + ny * (my - (y0 + y1) / 2.0) >= 0.0 { 1.0 } else { -1.0 };
            let curve = |side: f64| {
                let c = (mx + side * nx * bow, my + side * ny * bow);
                Route { from: boundary(a, c.0, c.1), bend: Some(c), to: boundary(b, c.0, c.1), label: (0.0, 0.0) }
            };
            let met = |r: &Route| {
                let p = r.pieces();
                let arrows = lines.iter().filter(|l| p.iter().any(|q| cross(*q, **l))).count();
                let behind = nodes.iter().filter(|n| n.name != a.name && n.name != b.name && p.iter().any(|q| through(*q, area(n)))).count();
                arrows + 3 * behind
            };
            let (this, other) = (curve(out), curve(-out));
            Some(if met(&other) < met(&this) { other } else { this })
        })
        .collect();
    let pieces: Vec<Vec<(Point, Point)>> = out.iter().map(|r| r.as_ref().map_or(Vec::new(), Route::pieces)).collect();
    let mut placed: Vec<Option<Area>> = vec![None; out.len()];
    // Twice, so that the first labels also make way for the last.
    for _ in 0..2 {
        for k in 0..out.len() {
            let Some(r) = &out[k] else { continue };
            let (w, h) = label_size(edges[k].1);
            let mut best = (usize::MAX, r.at(0.5));
            if !edges[k].1.is_empty() {
                for t in PLACES {
                    let here = (r.at(t), w, h);
                    let labels = placed.iter().enumerate().filter(|(j, p)| *j != k && p.is_some_and(|p| overlap(p, here))).count();
                    let boxes = nodes.iter().filter(|n| overlap(area(n), here)).count();
                    let lines = pieces.iter().enumerate().filter(|(j, p)| *j != k && p.iter().any(|q| through(*q, here))).count();
                    let cost = 20 * labels + 20 * boxes + lines;
                    if cost < best.0 {
                        best = (cost, here.0);
                    }
                }
                placed[k] = Some((best.1, w, h));
            }
            if let Some(r) = &mut out[k] {
                r.label = best.1;
            }
        }
    }
    out
}

/// The diagram as an APA figure. `labels` maps a parameter name (as [`Edge::param`]) to the text shown on its arrow.
pub fn svg(d: &Diagram, labels: &BTreeMap<String, String>, alt: &str) -> String {
    let pad = 30.0;
    let edges: Vec<(&Edge, &str)> = d.edges.iter().filter(|e| !e.absent()).map(|e| (e, labels.get(&e.param()).map_or("", String::as_str))).collect();
    let routes = routes(&d.nodes, &edges);
    let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for n in &d.nodes {
        let (w, h) = size(n.kind, &n.name);
        x0 = x0.min(n.x - w / 2.0);
        x1 = x1.max(n.x + w / 2.0);
        y0 = y0.min(n.y - h / 2.0);
        y1 = y1.max(n.y + h / 2.0);
    }
    if !x0.is_finite() {
        (x0, y0, x1, y1) = (0.0, 0.0, 100.0, 100.0);
    }
    // Covariance curves bow outward: take in their apexes (and room for their labels).
    for r in routes.iter().flatten().filter(|r| r.bend.is_some()) {
        let (ax, ay) = r.at(0.5);
        x0 = x0.min(ax - 20.0);
        x1 = x1.max(ax + 20.0);
        y0 = y0.min(ay - 14.0);
        y1 = y1.max(ay + 14.0);
    }
    let (vx, vy, vw, vh) = (x0 - pad - 30.0, y0 - pad - 30.0, x1 - x0 + 2.0 * pad + 60.0, y1 - y0 + 2.0 * pad + 60.0);
    let mut s = String::new();
    let _ = write!(
        s,
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{vx:.1} {vy:.1} {vw:.1} {vh:.1}" width="{vw:.0}" height="{vh:.0}" role="img" aria-label="{}" font-family="{FONT}" font-size="14"><defs><marker id="arrow" viewBox="0 0 10 10" refX="10" refY="5" markerWidth="8" markerHeight="8" orient="auto-start-reverse"><path d="M0,0 L10,5 L0,10 z" fill="#000"/></marker></defs><rect x="{vx:.1}" y="{vy:.1}" width="{vw:.1}" height="{vh:.1}" fill="#fff"/>"##,
        esc(alt)
    );
    let drawn = || edges.iter().zip(&routes).filter_map(|((e, l), r)| r.as_ref().map(|r| (esc(&e.param()), *l, r)));
    for (key, _, r) in drawn() {
        let ((sx, sy), (ex, ey)) = (r.from, r.to);
        let _ = match r.bend {
            Some((cx, cy)) => write!(s, r##"<path data-param="{key}" d="M{sx:.1},{sy:.1} Q{cx:.1},{cy:.1} {ex:.1},{ey:.1}" fill="none" stroke="#000" stroke-width="1.2" marker-start="url(#arrow)" marker-end="url(#arrow)"/>"##),
            None => write!(s, r##"<line data-param="{key}" x1="{sx:.1}" y1="{sy:.1}" x2="{ex:.1}" y2="{ey:.1}" stroke="#000" stroke-width="1.2" marker-end="url(#arrow)"/>"##),
        };
    }
    // After every line, so that none is drawn over a number.
    for (_, label, r) in drawn().filter(|x| !x.1.is_empty()) {
        let ((w, h), (lx, ly)) = (label_size(label), r.label);
        let _ = write!(s, r##"<rect x="{:.1}" y="{:.1}" width="{w:.1}" height="{h}" fill="#fff"/><text x="{lx:.1}" y="{:.1}" text-anchor="middle">{}</text>"##, lx - w / 2.0, ly - 10.0, ly + 4.0, esc(label));
    }
    for n in &d.nodes {
        let (w, h) = size(n.kind, &n.name);
        match n.kind {
            NodeKind::Observed => {
                let _ = write!(s, r##"<rect x="{:.1}" y="{:.1}" width="{w}" height="{h}" fill="#fff" stroke="#000" stroke-width="1.2"/>"##, n.x - w / 2.0, n.y - h / 2.0);
            }
            NodeKind::Latent => {
                let _ = write!(s, r##"<ellipse cx="{:.1}" cy="{:.1}" rx="{}" ry="{}" fill="#fff" stroke="#000" stroke-width="1.2"/>"##, n.x, n.y, w / 2.0, h / 2.0);
            }
            NodeKind::Composite => {
                // A hexagon marks a composite (formed by its indicators).
                let (a, b) = (w / 2.0, h / 2.0);
                let pts = [(n.x - a, n.y), (n.x - a / 2.0, n.y - b), (n.x + a / 2.0, n.y - b), (n.x + a, n.y), (n.x + a / 2.0, n.y + b), (n.x - a / 2.0, n.y + b)];
                let p: Vec<String> = pts.iter().map(|(x, y)| format!("{x:.1},{y:.1}")).collect();
                let _ = write!(s, r##"<polygon points="{}" fill="#fff" stroke="#000" stroke-width="1.2"/>"##, p.join(" "));
            }
        }
        let _ = write!(s, r#"<text x="{:.1}" y="{:.1}" text-anchor="middle">{}</text>"#, n.x, n.y + 4.5, esc(&n.name));
    }
    s.push_str("</svg>");
    s
}

/// Alternative text: what the diagram shows, in sentences.
pub fn alt_text(d: &Diagram, labels: &BTreeMap<String, String>, what: &str) -> String {
    let lab = |e: &Edge| labels.get(&e.param()).map(|l| format!(" ({l})")).unwrap_or_default();
    let mut parts = vec![format!("Path diagram of the {what}.")];
    for n in d.nodes.iter().filter(|n| n.kind != NodeKind::Observed) {
        let ind: Vec<String> = d
            .edges
            .iter()
            .filter(|e| (e.kind == EdgeKind::Loading && e.from == n.name) || (e.kind == EdgeKind::Composite && e.to == n.name))
            .map(|e| format!("{}{}", if e.kind == EdgeKind::Loading { &e.to } else { &e.from }, lab(e)))
            .collect();
        if !ind.is_empty() {
            parts.push(format!("{} is {} {}.", n.name, if n.kind == NodeKind::Latent { "a latent variable measured by" } else { "a composite formed from" }, ind.join(", ")));
        }
    }
    let reg: Vec<String> = d.edges.iter().filter(|e| e.kind == EdgeKind::Regression).map(|e| format!("{} to {}{}", e.from, e.to, lab(e))).collect();
    if !reg.is_empty() {
        parts.push(format!("Paths: {}.", reg.join("; ")));
    }
    let cov: Vec<String> = d.edges.iter().filter(|e| e.kind == EdgeKind::Covariance && !e.absent()).map(|e| format!("{} with {}{}", e.from, e.to, lab(e))).collect();
    if !cov.is_empty() {
        parts.push(format!("Covariances: {}.", cov.join("; ")));
    }
    let apart: Vec<String> = d.edges.iter().filter(|e| e.absent()).map(|e| format!("{} with {}", e.from, e.to)).collect();
    if !apart.is_empty() {
        parts.push(format!("Covariances held at 0: {}.", apart.join("; ")));
    }
    if !labels.is_empty() {
        parts.push("Values are standardized estimates.".into());
    }
    parts.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_level_relations_carry_their_level() {
        let d = structure("level: 1
burn ~ wload
level: 2
burn ~ wload").unwrap();
        let levels: Vec<Option<&str>> = d.edges.iter().map(|e| e.level.as_deref()).collect();
        assert_eq!(levels, [Some("within"), Some("between")]);
        assert!(structure("y ~ x").unwrap().edges[0].level.is_none());
    }

    #[test]
    fn a_bifactor_model_has_its_narrow_factors_under_the_items() {
        let mut d = structure("g =~ a1 + a2 + a3 + b1 + b2 + b3\na =~ a1 + a2 + a3\nb =~ b1 + b2 + b3\ng ~~ 0*a\ng ~~ 0*b\na ~~ 0*b\na1 ~~ b1").unwrap();
        layout(&mut d, &BTreeMap::new());
        let at = |n: &str| d.nodes.iter().find(|x| x.name == n).map(|x| (x.x, x.y)).unwrap();
        assert!(at("g").1 < at("a2").1 && at("a2").1 < at("a").1);
        assert_eq!((at("a").0, at("b").0), (at("a2").0, at("b2").0));
        let s = svg(&d, &BTreeMap::new(), "");
        assert!(s.contains("a1 ~~ b1") && !s.contains("g ~~ a"));
        assert!(alt_text(&d, &BTreeMap::new(), "model").contains("Covariances held at 0: g with a; g with b; a with b."));
    }

    /// A growth model of `n` occasions, with a label on every arrow.
    fn growth(n: usize, more: &str) -> Diagram {
        let line = |f: &str| format!("{f} =~ {}\n", (1..=n).map(|k| format!("score_{k}")).collect::<Vec<_>>().join(" + "));
        let mut d = structure(&(line("start") + &line("growth") + more + "start ~~ growth")).unwrap();
        layout(&mut d, &BTreeMap::new());
        d
    }

    #[test]
    fn a_growth_diagram_can_be_read() {
        for (n, more) in [(4, ""), (4, "start ~ hours\ngrowth ~ hours\n"), (6, "start ~ hours\ngrowth ~ hours\n"), (4, "start ~ hours\ngrowth ~ hours\nlater ~ start + growth\n")] {
            let d = growth(n, more);
            let edges: Vec<(&Edge, &str)> = d.edges.iter().map(|e| (e, "−.16")).collect();
            let all: Vec<Route> = routes(&d.nodes, &edges).into_iter().map(Option::unwrap).collect();
            let (w, h) = label_size("−.16");
            for (k, r) in all.iter().enumerate() {
                for o in &all[k + 1..] {
                    assert!(!overlap((r.label, w, h), (o.label, w, h)), "{n} {more}: {}", edges[k].0.param());
                }
                for b in d.nodes.iter().filter(|b| b.name != edges[k].0.from && b.name != edges[k].0.to) {
                    let (bw, bh) = size(b.kind, &b.name);
                    assert!(!r.pieces().iter().any(|p| through(*p, ((b.x, b.y), bw, bh))), "{n} {more}: {} passes behind {}", edges[k].0.param(), b.name);
                }
            }
        }
    }

    /// The editor's own routes are checked against the same numbers in app/ui/src/diagram.test.ts.
    #[test]
    fn the_editor_draws_the_same_lines() {
        let d = growth(3, "start ~ hours\ngrowth ~ hours\n");
        let at: Vec<(&str, f64, f64)> = d.nodes.iter().map(|n| (n.name.as_str(), n.x, n.y)).collect();
        assert_eq!(at, [("start", 470.0, 305.0), ("growth", 470.0, 455.0), ("score_1", 670.0, 316.0), ("score_2", 670.0, 380.0), ("score_3", 670.0, 444.0), ("hours", 230.0, 380.0)]);
        let edges: Vec<(&Edge, &str)> = d.edges.iter().map(|e| (e, ".50")).collect();
        let labels: Vec<(i64, i64)> = routes(&d.nodes, &edges).iter().flatten().map(|r| (r.label.0.round() as i64, r.label.1.round() as i64)).collect();
        assert_eq!(labels, [(577, 311), (573, 344), (562, 369), (562, 391), (573, 416), (577, 449), (346, 344), (346, 416), (396, 380)]);
    }

    #[test]
    fn structure_and_layout() {
        let mut d = structure("f =~ a*x1 + x2 + x3\ng <~ x4 + x5\ny ~ f + g\nx1 ~~ x2\nab := a*2\ny ~ 1").unwrap();
        assert_eq!(d.nodes.iter().filter(|n| n.kind == NodeKind::Latent).count(), 1);
        assert_eq!(d.nodes.iter().find(|n| n.name == "g").unwrap().kind, NodeKind::Composite);
        assert_eq!(d.edges.len(), 3 + 2 + 2 + 1);
        assert_eq!(d.edges[0].modifier.as_deref(), Some("a"));
        assert_eq!(d.extras, vec!["ab := a*2".to_string(), "y ~ 1".to_string()]);
        let mut fixed = BTreeMap::new();
        fixed.insert("y".to_string(), [999.0, 50.0]);
        layout(&mut d, &fixed);
        let y = d.nodes.iter().find(|n| n.name == "y").unwrap();
        assert_eq!((y.x, y.y), (999.0, 50.0));
        let f = d.nodes.iter().find(|n| n.name == "f").unwrap();
        let x1 = d.nodes.iter().find(|n| n.name == "x1").unwrap();
        assert!(x1.x < f.x, "indicators of the first column sit to its left");
        let svg = svg(&d, &BTreeMap::from([("f =~ x1".to_string(), ".77".to_string())]), "alt");
        assert!(svg.contains(r#"data-param="f =~ x1""#) && svg.contains(".77") && svg.contains("<ellipse") && svg.contains("<polygon"));
    }
}
