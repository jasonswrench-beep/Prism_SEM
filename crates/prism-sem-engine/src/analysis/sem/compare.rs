//! Several candidate models side by side, with χ² difference tests between those fitted to the same data.

use prismqda_stats::dist::chisq_sf;

use super::model::Model;
use super::{core, ordinal, prepare, Spec, METHOD_VERSION};
use crate::model::Dataset;
use crate::analysis::common::{self, *};
use crate::apa::no_leading_zero;
use crate::error::{Error, Result};
use crate::result::{ResultBundle, Table};

fn plain_scaled(name: &str) -> String {
    format!("{name}.scaled")
}

/// A model with ordinal variables, fitted again.
struct Again {
    model: Model,
    theta: Vec<f64>,
    chisq: f64,
    samples: Vec<ordinal::Sample>,
}

impl Again {
    fn names(&self) -> Vec<String> {
        let mut n = ordinal::Layout::of(&self.model).names(&self.model);
        n.sort();
        n
    }
}

fn refit(data: &Dataset, b: &ResultBundle) -> Option<Again> {
    let spec: Spec = serde_json::from_value(b.settings.clone()).ok()?;
    let pr = prepare(data, &spec).ok()?;
    let c = core(&pr, &spec).ok()?;
    Some(Again { chisq: c.m.chisq, theta: c.fit.theta, model: c.model, samples: pr.ordinal? })
}

/// Why the χ² of these models can't be compared, in words that name the difference.
fn difference(models: &[&(String, &ResultBundle)]) -> &'static str {
    let differ = |of: &dyn Fn(&ResultBundle) -> String| models.iter().any(|m| of(m.1) != of(models[0].1));
    let group = |b: &ResultBundle| b.settings.get("group").and_then(serde_json::Value::as_str).unwrap_or_default().to_string();
    // The observed covariances list the variables a model was fitted to.
    let variables = |b: &ResultBundle| {
        let mut v: Vec<String> = b.tables.iter().find(|t| t.id == "observed" || t.id == "observed.1").map_or(Vec::new(), |t| t.rows.iter().map(|r| format!("{:?}", r.first())).collect());
        v.sort();
        v.join(" ")
    };
    if differ(&variables) {
        "These models were not fitted to the same variables"
    } else if differ(&|b| b.cases.analyzed.to_string()) {
        "These models were not fitted to the same cases"
    } else if differ(&group) {
        if models.iter().any(|m| group(m.1).is_empty()) {
            "Some of these models are fitted to the groups and others to all the cases together"
        } else {
            "These models are fitted to different groups"
        }
    } else {
        "These models were not fitted to the same data in the same way"
    }
}

pub const COMPARE: &str = "sem_compare";

/// Compares fitted models, from the least to the most restricted. `models` are their names and results. The difference
/// test for ordinal variables needs the models themselves, not only their results, so they are fitted again to `data`.
pub fn run(models: &[(String, &ResultBundle)], data: Option<&Dataset>) -> Result<ResultBundle> {
    if models.len() < 2 {
        return Err(Error::Invalid("Choose at least two estimated models to compare.".into()));
    }
    if let Some((n, _)) = models.iter().find(|(_, b)| !b.is_ok() || b.number("fit.chisq").is_none()) {
        return Err(Error::Invalid(format!("{n} has no fit to compare. Estimate it first.")));
    }
    let mut sorted: Vec<&(String, &ResultBundle)> = models.iter().collect();
    let f = |b: &ResultBundle, k: &str| b.number(&format!("fit.{k}")).unwrap_or(f64::NAN);
    sorted.sort_by(|a, b| f(a.1, "df").total_cmp(&f(b.1, "df")));
    let first = sorted[0].1;
    // The log-likelihood of the unrestricted model depends only on the variables and the cases.
    let same = |a: &ResultBundle, b: &ResultBundle| a.cases.analyzed == b.cases.analyzed && (f(a, "unrestricted.logl") - f(b, "unrestricted.logl")).abs() <= 1e-6 * f(a, "unrestricted.logl").abs();
    let one_data = sorted.iter().all(|m| same(first, m.1));
    let least_squares = sorted.iter().all(|m| m.1.text("estimator") == Some("WLSMV"));
    let again: Vec<Again> = if least_squares { data.map_or(Vec::new(), |d| sorted.iter().map(|m| refit(d, m.1)).collect::<Option<_>>().unwrap_or_default()) } else { Vec::new() };
    let one_data = one_data || again.len() == sorted.len() && again.iter().all(|a| a.samples.len() == again[0].samples.len() && a.names() == again[0].names() && a.samples.iter().zip(&again[0].samples).all(|(x, y)| x.n == y.n));
    let estimator = |b: &ResultBundle| b.settings.get("estimator").cloned().unwrap_or_default();
    let one_method = sorted.iter().all(|m| estimator(m.1) == estimator(first));
    let scaled = one_method && f(first, "chisq.scaling.factor").is_finite();

    let mut b = common::bundle(COMPARE, METHOD_VERSION, "Model comparison".into(), serde_json::json!({ "models": models.iter().map(|m| &m.0).collect::<Vec<_>>() }), first.cases.clone(), String::new());
    let mut rows = Vec::new();
    for (k, (name, m)) in sorted.iter().enumerate() {
        let key = format!("model.{}", k + 1);
        set_text(&mut b, format!("{key}.name"), name.clone());
        let robust = f(m, "chisq.scaling.factor").is_finite();
        let pick = |plain: &str, corrected: &str| if robust && f(m, corrected).is_finite() { f(m, corrected) } else if robust && f(m, &plain_scaled(plain)).is_finite() { f(m, &plain_scaled(plain)) } else { f(m, plain) };
        let v = [f(m, "chisq"), f(m, "df"), pick("chisq", "chisq.scaled"), pick("cfi", "cfi.robust"), pick("tli", "tli.robust"), pick("rmsea", "rmsea.robust"), f(m, "srmr"), f(m, "aic"), f(m, "bic")];
        for (n, x) in ["chisq", "df", "shown", "cfi", "tli", "rmsea", "srmr", "aic", "bic"].iter().zip(v) {
            set(&mut b, format!("{key}.{n}"), x);
        }
        let small = |x: f64| text(no_leading_zero(x, 3));
        rows.push(vec![text(name.clone()), num(v[2], 2), num(v[1], 0), small(v[3]), small(v[4]), small(v[5]), small(v[6]), num(v[7], 1), num(v[8], 1)]);
    }
    set(&mut b, "models", sorted.len() as f64);
    let mut notes = vec![if one_data { if least_squares { "Weighted least squares has no likelihood, so there is no AIC or BIC.".to_string() } else { "Lower AIC and BIC are better.".to_string() } } else { format!("{}, so their χ²{} can't be compared.", difference(&sorted), if least_squares { "" } else { ", AIC and BIC" }) }];
    if scaled {
        notes.push(if least_squares { "χ², CFI, TLI and RMSEA are the scaled ones." } else { "χ² is the scaled test; CFI, TLI and RMSEA are the robust ones." }.into());
    }
    b.tables.push(Table { id: "compare".into(), title: "Fit of the models".into(), columns: ["Model", "χ²", "df", "CFI", "TLI", "RMSEA", "SRMR", "AIC", "BIC"].map(String::from).to_vec(), rows, footnotes: notes });

    if one_data && one_method {
        let mut rows = Vec::new();
        let mut odd = false;
        for (k, w) in sorted.windows(2).enumerate() {
            let (a, c) = (w[0].1, w[1].1);
            let (da, dc) = (f(a, "df"), f(c, "df"));
            let ddf = dc - da;
            if ddf <= 0.0 {
                continue;
            }
            let plain = f(c, "chisq") - f(a, "chisq");
            // Satorra & Bentler (2001): the difference divided by its own scaling factor. A saturated model has none.
            let d = if least_squares {
                let Some((x, _)) = again.get(k).zip(again.get(k + 1)).and_then(|(a, c)| ordinal::difference((&a.model, &a.theta, a.chisq), (&c.model, &c.theta, c.chisq), &a.samples)) else { continue };
                x
            } else if scaled {
                let own = |b: &ResultBundle, df: f64| if df > 0.0 { df * f(b, "chisq.scaling.factor") } else { 0.0 };
                plain / ((own(c, dc) - own(a, da)) / ddf)
            } else {
                plain
            };
            let p = if d.is_finite() && d >= 0.0 { chisq_sf(d, ddf) } else { f64::NAN };
            odd |= p.is_nan();
            let key = format!("diff.{}", k + 1);
            let at = |i: usize, n: &str| b.number(&format!("model.{i}.{n}")).unwrap_or(f64::NAN);
            let (dcfi, drmsea) = (at(k + 2, "cfi") - at(k + 1, "cfi"), at(k + 2, "rmsea") - at(k + 1, "rmsea"));
            for (n, x) in [("chisq", d), ("df", ddf), ("p", p), ("dcfi", dcfi), ("drmsea", drmsea)] {
                set(&mut b, format!("{key}.{n}"), x);
            }
            rows.push(vec![text(format!("{} against {}", w[1].0, w[0].0)), num(d, 2), num(ddf, 0), if p.is_finite() { common::p(p) } else { text("") }, text(no_leading_zero(dcfi, 3)), text(no_leading_zero(drmsea, 3))]);
        }
        if !rows.is_empty() {
            let mut footnotes = vec![format!(
                "{} A small p means the more restricted model fits worse. The test holds only when the more restricted model is a special case of the other, with some of its parameters fixed or held equal.",
                if least_squares { "Scaled and shifted χ² difference tests (Satorra, 2000; Asparouhov & Muthén, 2010)." } else if scaled { "Satorra-Bentler (2001) scaled χ² difference tests." } else { "χ² difference tests." }
            )];
            if odd {
                footnotes.push("A difference below zero has no p value: those models are not nested, or the scaled test can't be used for them.".into());
            }
            b.tables.push(Table { id: "difference".into(), title: "Difference tests".into(), columns: ["Models", "Δχ²", "Δdf", "p", "ΔCFI", "ΔRMSEA"].map(String::from).to_vec(), rows, footnotes });
        }
    } else if !one_method {
        b.tables[0].footnotes.push("The models were estimated by different methods, so no difference test is given.".into());
    }
    b.method_note = "Models in order of their degrees of freedom. Computed by Prism SEM.".into();
    Ok(b)
}
