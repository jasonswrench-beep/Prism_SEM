//! One candidate model: its syntax, its diagram, its settings, and the results last estimated for it.
//!
//! The syntax is the model. The diagram is read from it, and a change made on the diagram is written back into it in
//! place, so the two can't disagree. A variable placed on the canvas before any arrow reaches it can't be written in the
//! syntax; it is kept beside it, in `loose`, until an arrow does. While the syntax has a mistake in it, the diagram stays
//! as it was when the syntax could last be read.

use std::time::{Duration, Instant};

use prism_sem_engine::analysis::sem::diagram::{self, Diagram, EdgeKind, Node, NodeKind};
use prism_sem_engine::analysis::sem::edit::{self, Edit};
use prism_sem_engine::analysis::sem::{identify, matrix, syntax, Estimator, Missing, Spec};
use prism_sem_engine::apa;
use prism_sem_engine::result::ResultBundle;
use prism_sem_engine::Dataset;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::project::{Data, Layout, Loaded};

/// How a model is estimated: the settings of [`Spec`] that this version offers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    pub estimator: Estimator,
    pub missing: Missing,
    pub std_lv: bool,
    pub meanstructure: bool,
    pub growth: bool,
    pub fixed_x: bool,
    pub level: f64,
    pub bootstrap: usize,
    pub bias_corrected: bool,
    pub monte_carlo: usize,
    pub seed: u64,
}

impl Default for Options {
    fn default() -> Self {
        let s = Spec::default();
        Options { estimator: s.estimator, missing: s.missing, std_lv: s.std_lv, meanstructure: s.meanstructure, growth: s.growth, fixed_x: s.fixed_x, level: s.level, bootstrap: 0, bias_corrected: false, monte_carlo: 20_000, seed: s.seed }
    }
}

/// What a set of results was made from.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Stored {
    pub text: String,
    pub options: Options,
    /// The fingerprint of the data.
    pub data: String,
    pub bundle: ResultBundle,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Loose {
    pub name: String,
    pub kind: NodeKind,
}

#[derive(Debug, Clone, PartialEq)]
struct Snapshot {
    text: String,
    layout: Layout,
    loose: Vec<Loose>,
    options: Options,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Model {
    pub id: u32,
    pub name: String,
    #[serde(default)]
    pub text: String,
    /// The variables whose places have been chosen; the others are laid out automatically.
    #[serde(default)]
    pub layout: Layout,
    #[serde(default)]
    loose: Vec<Loose>,
    #[serde(default)]
    pub options: Options,
    #[serde(default)]
    pub result: Option<Stored>,
    /// The diagram of the syntax when it could last be read.
    #[serde(skip)]
    diagram: Diagram,
    #[serde(skip)]
    undo: Vec<Snapshot>,
    #[serde(skip)]
    redo: Vec<Snapshot>,
    /// When the last change was typing, so that a run of it is one step to undo.
    #[serde(skip)]
    typed: Option<Instant>,
}

const UNDO_STEPS: usize = 200;

impl Model {
    pub fn new(id: u32, name: &str) -> Self {
        Model { id, name: name.into(), text: String::new(), layout: Layout::new(), loose: Vec::new(), options: Options::default(), result: None, diagram: Diagram::default(), undo: Vec::new(), redo: Vec::new(), typed: None }
    }

    /// A copy to change, with the results it starts from.
    pub fn copy(&self, id: u32, name: &str) -> Self {
        Model { id, name: name.into(), undo: Vec::new(), redo: Vec::new(), typed: None, ..self.clone() }
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot { text: self.text.clone(), layout: self.layout.clone(), loose: self.loose.clone(), options: self.options.clone() }
    }

    fn restore(&mut self, s: Snapshot) {
        (self.text, self.layout, self.loose, self.options) = (s.text, s.layout, s.loose, s.options);
        self.typed = None;
        self.refresh();
    }

    fn remember(&mut self, before: Snapshot) {
        if before == self.snapshot() {
            return;
        }
        self.undo.push(before);
        if self.undo.len() > UNDO_STEPS {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.typed = None;
    }

    pub fn undo(&mut self) {
        if let Some(s) = self.undo.pop() {
            self.redo.push(self.snapshot());
            self.restore(s);
        }
    }

    pub fn redo(&mut self) {
        if let Some(s) = self.redo.pop() {
            self.undo.push(self.snapshot());
            self.restore(s);
        }
    }

    /// Reads the syntax again after it changed. An empty syntax is an empty diagram, not a mistake.
    pub fn refresh(&mut self) {
        if is_blank(&self.text) {
            self.diagram = Diagram::default();
        } else if let Ok(d) = diagram::structure(&self.text) {
            self.diagram = d;
        }
        let d = &self.diagram;
        self.loose.retain(|l| match d.nodes.iter().find(|n| n.name == l.name) {
            None => true,
            // A latent variable that has lost its indicators still appears in a path: remember what it is.
            Some(n) => l.kind != NodeKind::Observed && n.kind == NodeKind::Observed,
        });
    }

    fn mistake(&self) -> Option<Value> {
        if is_blank(&self.text) {
            return None;
        }
        let message = syntax::parse(&self.text).err()?.to_string();
        Some(json!({ "line": syntax::error_line(&self.text, &message), "message": message }))
    }

    /// The diagram as it is drawn: the syntax's own variables and those not joined to anything yet, all in place.
    pub fn drawn(&self) -> Diagram {
        let mut d = self.diagram.clone();
        let mut alone = Vec::new();
        for l in &self.loose {
            match d.nodes.iter_mut().find(|n| n.name == l.name) {
                Some(n) => n.kind = l.kind,
                None => alone.push(l),
            }
        }
        diagram::layout(&mut d, &self.layout);
        for l in alone {
            let at = self.layout.get(&l.name).copied().unwrap_or_else(|| free_spot(&d, &l.name, l.kind));
            d.nodes.push(Node { name: l.name.clone(), kind: l.kind, x: at[0], y: at[1] });
        }
        d
    }

    /// Keeps every variable where it is now, before a change that would lay the others out again.
    fn pin(&mut self) {
        for n in self.drawn().nodes {
            self.layout.insert(n.name, [n.x, n.y]);
        }
    }

    pub fn set_text(&mut self, text: &str) {
        let before = self.snapshot();
        if text == self.text {
            return;
        }
        let more = self.typed.is_some_and(|t| t.elapsed() < Duration::from_secs(2));
        self.text = text.to_string();
        self.refresh();
        if !more {
            self.remember(before);
        }
        self.typed = Some(Instant::now());
    }

    pub fn set_options(&mut self, options: Options) {
        let before = self.snapshot();
        self.options = options;
        self.remember(before);
    }

    pub fn move_to(&mut self, places: Layout) {
        let before = self.snapshot();
        self.pin();
        let known: Vec<String> = self.layout.keys().cloned().collect();
        self.layout.extend(places.into_iter().filter(|(n, p)| known.contains(n) && p.iter().all(|v| v.is_finite() && v.abs() < 1e5)));
        self.remember(before);
    }

    pub fn auto_layout(&mut self) {
        let before = self.snapshot();
        self.layout.clear();
        self.remember(before);
    }

    /// Puts a variable on the canvas before any arrow reaches it.
    pub fn place(&mut self, name: &str, kind: NodeKind, at: Option<[f64; 2]>, data: Option<&Loaded>) -> Result<(), String> {
        let in_data = data.is_some_and(|d| d.has(name));
        if syntax::parse(&format!("{name} ~ x")).is_err() || name == "x:x" {
            return Err("Use letters, digits, _ and . in a name, starting with a letter.".into());
        }
        if kind != NodeKind::Observed && in_data {
            return Err(format!("{name} is a variable in the data. Give the latent variable a name of its own."));
        }
        if self.drawn().nodes.iter().any(|n| n.name == name) {
            return Err(format!("{name} is already in the diagram."));
        }
        let before = self.snapshot();
        self.pin();
        self.loose.push(Loose { name: name.into(), kind });
        let at = at.filter(|p| p.iter().all(|v| v.is_finite())).unwrap_or_else(|| {
            let mut d = self.drawn();
            d.nodes.pop();
            free_spot(&d, name, kind)
        });
        self.layout.insert(name.into(), at);
        self.remember(before);
        Ok(())
    }

    /// A change made on the diagram or in the list of paths.
    pub fn edit(&mut self, e: &Edit, data: Option<&Loaded>) -> Result<(), String> {
        if self.mistake().is_some() {
            return Err("Correct the mistake in the syntax first; the diagram can't be changed until then.".into());
        }
        let before = self.snapshot();
        let was = self.drawn();
        let in_text = |n: &str| self.diagram.nodes.iter().any(|x| x.name == n);
        let text = match e {
            Edit::RemoveVariable { name } if !in_text(name) => self.text.clone(),
            Edit::Rename { name, new } => {
                if data.is_some_and(|d| d.has(new)) && was.nodes.iter().any(|n| &n.name == name && n.kind != NodeKind::Observed) {
                    return Err(format!("{new} is a variable in the data. Give the latent variable a name of its own."));
                }
                if was.nodes.iter().any(|n| &n.name == new) {
                    return Err(format!("{new} is already in the diagram."));
                }
                edit::apply(&self.text, e).map_err(|e| e.to_string())?
            }
            _ => edit::apply(&self.text, e).map_err(|e| e.to_string())?,
        };
        self.pin();
        match e {
            Edit::RemoveVariable { name } => {
                self.layout.remove(name);
                self.loose.retain(|l| &l.name != name);
            }
            Edit::Rename { name, new } => {
                if let Some(p) = self.layout.remove(name) {
                    self.layout.insert(new.clone(), p);
                }
                for l in self.loose.iter_mut().filter(|l| &l.name == name) {
                    l.name = new.clone();
                }
            }
            _ => {}
        }
        self.text = text;
        self.refresh();
        // A variable whose last arrow is gone stays on the canvas as what it was.
        let gone = match e {
            Edit::RemoveVariable { name } | Edit::Rename { name, .. } => Some(name),
            _ => None,
        };
        let now = self.drawn();
        for n in was.nodes.iter().filter(|n| Some(&n.name) != gone) {
            let same = now.nodes.iter().any(|m| m.name == n.name && (m.kind == n.kind || n.kind == NodeKind::Observed));
            if !same {
                self.loose.retain(|l| l.name != n.name);
                self.loose.push(Loose { name: n.name.clone(), kind: n.kind });
            }
        }
        self.remember(before);
        Ok(())
    }

    pub fn spec(&self) -> Spec {
        spec(&self.text, &self.options)
    }

    /// Whether the results are those of the model and data as they are now. Comments and spacing don't matter.
    pub fn status(&self, data: Option<&Loaded>) -> &'static str {
        let Some(r) = &self.result else { return "none" };
        let same_model = r.text == self.text || matches!((syntax::parse(&r.text), syntax::parse(&self.text)), (Ok(a), Ok(b)) if a == b);
        if same_model && r.options == self.options && data.is_some_and(|d| d.fingerprint == r.data) {
            "current"
        } else {
            "stale"
        }
    }

    pub fn view(&self, data: Option<&Loaded>) -> Value {
        json!({
            "id": self.id, "name": self.name, "text": self.text, "options": self.options, "status": self.status(data),
            "diagram": self.drawn(), "mistake": self.mistake(), "can_undo": !self.undo.is_empty(), "can_redo": !self.redo.is_empty(),
        })
    }
}

pub fn spec(text: &str, o: &Options) -> Spec {
    Spec {
        model: text.into(),
        estimator: o.estimator,
        missing: o.missing,
        std_lv: o.std_lv,
        meanstructure: o.meanstructure,
        growth: o.growth,
        fixed_x: o.fixed_x,
        level: o.level,
        bootstrap: o.bootstrap,
        bias_corrected: o.bias_corrected,
        // The bootstrap already gives intervals for the effects.
        monte_carlo: if o.bootstrap > 0 { 0 } else { o.monte_carlo },
        seed: o.seed,
        ..Spec::default()
    }
}

fn is_blank(text: &str) -> bool {
    text.lines().all(|l| l.split(['#', '!']).next().unwrap_or("").trim().is_empty())
}

/// The first place where a new variable touches nothing: beside the lowest one when they are alike, or else below it.
fn free_spot(d: &Diagram, name: &str, kind: NodeKind) -> [f64; 2] {
    let (w, h) = diagram::size(kind, name);
    let free = |x: f64, y: f64| {
        d.nodes.iter().all(|n| {
            let (nw, nh) = diagram::size(n.kind, &n.name);
            (n.x - x).abs() > (nw + w) / 2.0 + 24.0 || (n.y - y).abs() > (nh + h) / 2.0 + 20.0
        })
    };
    let left = d.nodes.iter().map(|n| n.x).fold(f64::INFINITY, f64::min);
    let left = if left.is_finite() { left } else { 120.0 };
    let top = d.nodes.iter().max_by(|a, b| a.y.total_cmp(&b.y)).map_or(90.0, |n| if n.kind == kind { n.y } else { n.y + 90.0 });
    let step = w + 28.0;
    (0..200).map(|k| [left + f64::from(k % 6) * step, top + f64::from(k / 6) * 90.0]).find(|p| free(p[0], p[1])).unwrap_or([left, top])
}

/// Whether the model can be estimated with these data, point by point, as the Model screen lists it.
pub fn check(m: &Model, data: Option<&Loaded>) -> Value {
    let mut items: Vec<Value> = Vec::new();
    let mut say = |id: &str, state: &str, text: String| items.push(json!({ "id": id, "state": state, "text": text }));
    let mut assumed: Vec<[String; 2]> = Vec::new();
    match data {
        Some(d) => {
            let n = match &*d.data {
                Data::Cases { dataset } => format!("Data loaded, {} cases", apa::thousands(dataset.n_rows())),
                Data::Matrix { matrix } => format!("Matrix entered, from {} cases", apa::thousands(matrix.n)),
            };
            say("data", "ok", n);
        }
        None => say("data", "problem", "Open data or enter a matrix".into()),
    }
    let drawn = m.drawn();
    if let Some(e) = m.mistake() {
        say("syntax", "problem", match e["line"].as_u64() {
            Some(l) => format!("The syntax has a mistake on line {l}"),
            None => format!("The syntax has a mistake. {}", e["message"].as_str().unwrap_or("")),
        });
    } else if m.diagram.edges.is_empty() {
        say("paths", "problem", "Draw the model, or type it in Syntax".into());
    }
    let mut fine = !m.diagram.edges.is_empty() && m.mistake().is_none();
    if let (Some(d), true) = (data, fine) {
        let usable = d.numeric();
        let observed = || m.diagram.nodes.iter().filter(|n| n.kind == NodeKind::Observed && !m.loose.iter().any(|l| l.name == n.name)).map(|n| n.name.clone());
        let unknown: Vec<String> = observed().filter(|n| !d.has(n)).collect();
        let words: Vec<String> = observed().filter(|n| d.has(n) && !usable.contains(n)).collect();
        if !unknown.is_empty() {
            say("variables", "problem", format!("{} {} not in the data", apa::series(&unknown), if unknown.len() == 1 { "is" } else { "are" }));
        }
        if !words.is_empty() {
            say("variables", "problem", format!("{} {} text, not numbers", apa::series(&words), if words.len() == 1 { "holds" } else { "hold" }));
        }
        fine = unknown.is_empty() && words.is_empty();
    }
    let latent: Vec<&Node> = drawn.nodes.iter().filter(|n| n.kind == NodeKind::Latent).collect();
    if !latent.is_empty() && m.mistake().is_none() {
        let loads = |f: &str| drawn.edges.iter().filter(|e| e.kind == EdgeKind::Loading && e.from == f).map(|e| e.modifier.clone().unwrap_or_default()).collect::<Vec<_>>();
        let bare: Vec<String> = latent.iter().filter(|n| loads(&n.name).is_empty()).map(|n| n.name.clone()).collect();
        let fixed_variance = |f: &str| m.diagram.extras.iter().any(|x| x.strip_prefix(&format!("{f} ~~ ")).and_then(|r| r.strip_suffix(&format!("*{f}"))).is_some_and(|v| v.parse::<f64>().is_ok_and(|v| v != 0.0)));
        let unscaled: Vec<String> = latent
            .iter()
            .filter(|n| {
                let l = loads(&n.name);
                let fixed = l.iter().any(|x| x.parse::<f64>().is_ok_and(|v| v != 0.0));
                !l.is_empty() && !m.options.std_lv && !fixed && !fixed_variance(&n.name) && l[0].split('*').any(|x| x == "NA")
            })
            .map(|n| n.name.clone())
            .collect();
        // One that is only drawn, and not in any path, is left out of the model rather than spoiling it.
        let (loose, bare): (Vec<String>, Vec<String>) = bare.into_iter().partition(|n| !m.diagram.nodes.is_empty() && !m.diagram.nodes.iter().any(|x| &x.name == n));
        if !loose.is_empty() {
            say("loose", "note", format!("{} {} no indicators yet, so {} left out", apa::series(&loose), if loose.len() == 1 { "has" } else { "have" }, if loose.len() == 1 { "it is" } else { "they are" }));
        }
        if !bare.is_empty() {
            say("scale", "problem", format!("{} {} no indicators yet. Draw paths to the variables that measure {}", apa::series(&bare), if bare.len() == 1 { "has" } else { "have" }, if bare.len() == 1 { "it" } else { "them" }));
            fine = false;
        } else if !unscaled.is_empty() {
            say("scale", "problem", format!("{} {} no scale. Fix one loading at 1, or the variance", apa::series(&unscaled), if unscaled.len() == 1 { "has" } else { "have" }));
            fine = false;
        } else {
            say("scale", "ok", if latent.len() == 1 { "The latent variable has a scale".into() } else { "Every latent variable has a scale".into() });
        }
    }
    let alone: Vec<String> = drawn.nodes.iter().filter(|n| n.kind == NodeKind::Observed && !m.diagram.nodes.iter().any(|x| x.name == n.name)).map(|n| n.name.clone()).collect();
    if !alone.is_empty() {
        say("alone", "note", format!("{} {} no arrows, so {} left out", apa::series(&alone), if alone.len() == 1 { "has" } else { "have" }, if alone.len() == 1 { "it is" } else { "they are" }));
    }
    if let (Some(d), true) = (data, fine) {
        // The cheapest settings that give the same model: identification doesn't depend on how it is estimated.
        let mut s = m.spec();
        (s.bootstrap, s.monte_carlo) = (0, 0);
        let prepared = match &*d.data {
            Data::Cases { dataset } => prism_sem_engine::analysis::sem::prepare(dataset, &s),
            Data::Matrix { matrix } => matrix::prepare(matrix, &s),
        };
        match prepared {
            Err(e) => {
                say("model", "problem", e.to_string());
                fine = false;
            }
            Ok(p) => {
                for q in p.model.params.iter().filter(|q| q.op == "~~" && q.i != q.j && !q.user && (q.free.is_some() || q.exo)) {
                    assumed.push([q.lhs.clone(), q.rhs.clone()]);
                }
                let id = identify::check(&p.model);
                if id.is_identified() {
                    let df = id.moments.saturating_sub(id.free);
                    say("identified", "ok", format!("Identified: {} known values, {} to estimate (df = {df})", id.moments, id.free));
                    if df == 0 {
                        say("fit", "note", "With no degrees of freedom the model fits perfectly, so its fit can't be tested".into());
                    }
                } else {
                    say("identified", "problem", id.message());
                    fine = false;
                }
                if let Data::Cases { dataset } = &*d.data {
                    say_missing(&mut say, dataset, &p.model.obs, m.options.missing);
                }
            }
        }
    }
    say("method", "ok", format!("Method: {}", method(&m.options)));
    let ready = fine && data.is_some();
    json!({ "id": m.id, "ready": ready, "items": items, "assumed": assumed })
}

fn say_missing(say: &mut impl FnMut(&str, &str, String), ds: &Dataset, used: &[String], how: Missing) {
    use prism_sem_engine::model::NumericCell;
    if how == Missing::Fiml {
        return;
    }
    let mut gone = vec![false; ds.n_rows()];
    for v in used {
        for (g, c) in gone.iter_mut().zip(ds.numeric_cells(v).unwrap_or_default()) {
            *g |= !matches!(c, NumericCell::Value(_));
        }
    }
    let n = gone.iter().filter(|g| **g).count();
    if n > 0 {
        say("missing", "note", format!("{} {} missing values and will be left out. To use them, choose full information under Method", apa::thousands(n), if n == 1 { "case has" } else { "cases have" }));
    }
}

pub fn method(o: &Options) -> String {
    let base = match (o.estimator, o.missing) {
        (Estimator::Mlr, Missing::Fiml) => "full information maximum likelihood, robust (MLR)",
        (_, Missing::Fiml) => "full information maximum likelihood",
        (Estimator::Mlr, _) => "robust maximum likelihood (MLR)",
        (Estimator::Mlm, _) => "robust maximum likelihood (MLM)",
        _ => "maximum likelihood",
    };
    if o.bootstrap > 0 {
        format!("{base}, with {} bootstrap samples", apa::thousands(o.bootstrap))
    } else {
        base.into()
    }
}
