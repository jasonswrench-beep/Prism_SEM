//! Models that take many lines to write by hand, written from a few choices: factors, a bifactor model, a higher-order
//! model and latent growth. What comes out is ordinary syntax, to read, draw on and change like any other.

use prism_sem_engine::analysis::sem::{syntax, Estimator};
use serde::Deserialize;

use crate::models::Options;
use crate::project::Loaded;

#[derive(Debug, Clone, Deserialize)]
pub struct Factor {
    pub name: String,
    pub items: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Occasion {
    pub variable: String,
    pub time: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    Linear,
    Quadratic,
    /// The first and last occasions set the scale, and the data say how far along the others are.
    Free,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Builder {
    /// Factors that covary.
    Factors { factors: Vec<Factor> },
    Bifactor { general: String, factors: Vec<Factor> },
    HigherOrder { general: String, factors: Vec<Factor> },
    Growth {
        occasions: Vec<Occasion>,
        shape: Shape,
        /// Hold the residual variances equal over time.
        #[serde(default)]
        equal_residuals: bool,
        /// Variables that predict where people start and how they change.
        #[serde(default)]
        predictors: Vec<String>,
    },
}

/// A number as it is written in the syntax.
fn number(v: f64) -> String {
    let s = format!("{v:.6}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn check_name(name: &str, taken: &mut Vec<String>, data: Option<&Loaded>) -> Result<(), String> {
    if name.is_empty() {
        return Err("Give every factor a name.".into());
    }
    if syntax::parse(&format!("{name} ~ x")).is_err() || name.contains(':') {
        return Err(format!("\"{name}\" can't be a name. Use letters, digits, _ and ., starting with a letter."));
    }
    if data.is_some_and(|d| d.has(name)) {
        return Err(format!("{name} is a variable in the data. Give the factor a name of its own."));
    }
    if taken.iter().any(|t| t == name) {
        return Err(format!("{name} is used twice."));
    }
    taken.push(name.into());
    Ok(())
}

fn check_factors(factors: &[Factor], general: Option<&str>, data: Option<&Loaded>) -> Result<(), String> {
    let mut taken = Vec::new();
    if let Some(g) = general {
        check_name(g, &mut taken, data)?;
        if factors.len() < 2 {
            return Err("This takes at least two groups of items.".into());
        }
    }
    if factors.is_empty() {
        return Err("Add at least one factor.".into());
    }
    let mut items: Vec<&String> = Vec::new();
    for f in factors {
        check_name(&f.name, &mut taken, data)?;
        if f.items.len() < 2 {
            return Err(format!("Give {} at least two items.", f.name));
        }
        for i in &f.items {
            if items.contains(&i) {
                return Err(format!("{i} is in two factors. Put it in one."));
            }
            items.push(i);
        }
    }
    Ok(())
}

/// Two loadings alone can't be told from the factor's part in them, so they are held equal.
fn measured(f: &Factor, pair: bool) -> String {
    let items = if pair && f.items.len() == 2 { f.items.iter().map(|i| format!("l_{}*{i}", f.name)).collect() } else { f.items.clone() };
    format!("{} =~ {}\n", f.name, items.join(" + "))
}

/// The syntax, and the settings it needs.
pub fn build(b: &Builder, options: &mut Options, data: Option<&Loaded>) -> Result<String, String> {
    let mut text = String::new();
    match b {
        Builder::Factors { factors } => {
            check_factors(factors, None, data)?;
            factors.iter().for_each(|f| text += &measured(f, false));
            options.growth = false;
        }
        Builder::Bifactor { general, factors } => {
            check_factors(factors, Some(general), data)?;
            let all: Vec<&str> = factors.iter().flat_map(|f| f.items.iter().map(String::as_str)).collect();
            text += "# Every item measures the general factor and its own narrower one.\n";
            text += &format!("{general} =~ {}\n", all.join(" + "));
            factors.iter().for_each(|f| text += &measured(f, true));
            text += "\n# The factors are uncorrelated.\n";
            let names: Vec<&str> = std::iter::once(general.as_str()).chain(factors.iter().map(|f| f.name.as_str())).collect();
            for (k, n) in names.iter().enumerate().take(names.len() - 1) {
                text += &format!("{n} ~~ {}\n", names[k + 1..].iter().map(|m| format!("0*{m}")).collect::<Vec<_>>().join(" + "));
            }
            options.std_lv = true;
            options.growth = false;
        }
        Builder::HigherOrder { general, factors } => {
            check_factors(factors, Some(general), data)?;
            factors.iter().for_each(|f| text += &measured(f, false));
            text += "\n# The higher-order factor accounts for what the factors share.\n";
            text += &measured(&Factor { name: general.clone(), items: factors.iter().map(|f| f.name.clone()).collect() }, true);
            options.std_lv = true;
            options.growth = false;
        }
        Builder::Growth { occasions, shape, equal_residuals, predictors } => {
            let need = if *shape == Shape::Quadratic { 4 } else { 3 };
            if occasions.len() < need {
                return Err(format!("This shape of growth takes at least {need} occasions."));
            }
            if occasions.windows(2).any(|w| !(w[0].time.is_finite() && w[1].time.is_finite() && w[0].time < w[1].time)) {
                return Err("Give the occasions in order, each with a later time than the one before.".into());
            }
            let mut seen: Vec<&String> = Vec::new();
            for v in occasions.iter().map(|o| &o.variable).chain(predictors) {
                if seen.contains(&v) {
                    return Err(format!("{v} is used twice."));
                }
                seen.push(v);
            }
            let mut names = vec!["start", "growth"];
            if *shape == Shape::Quadratic {
                names.push("curve");
            }
            let mut taken = Vec::new();
            for n in &names {
                check_name(n, &mut taken, data)?;
            }
            let line = |name: &str, by: &dyn Fn(usize, f64) -> String| format!("{name} =~ {}\n", occasions.iter().enumerate().map(|(k, o)| format!("{}*{}", by(k, o.time), o.variable)).collect::<Vec<_>>().join(" + "));
            let last = occasions.len() - 1;
            text += match shape {
                Shape::Free => "# The change from the first occasion to the last is 1. How far along the others are is estimated.\n",
                _ => "# The loadings are the times of measurement; start is the level at time 0.\n",
            };
            text += &line("start", &|_, _| "1".into());
            text += &line("growth", &|k, t| match shape {
                Shape::Free if k == 0 => "0".into(),
                Shape::Free if k == last => "1".into(),
                Shape::Free => "NA".into(),
                _ => number(t),
            });
            if *shape == Shape::Quadratic {
                text += &line("curve", &|_, t| number(t * t));
            }
            if !predictors.is_empty() {
                text.push('\n');
                names.iter().for_each(|n| text += &format!("{n} ~ {}\n", predictors.join(" + ")));
            }
            if *equal_residuals {
                text += "\n# Equal residual variances\n";
                occasions.iter().for_each(|o| text += &format!("{0} ~~ e*{0}\n", o.variable));
            }
            options.growth = true;
            options.std_lv = false;
            if options.estimator == Estimator::Wlsmv {
                options.estimator = Estimator::Ml;
            }
        }
    }
    Ok(text)
}
