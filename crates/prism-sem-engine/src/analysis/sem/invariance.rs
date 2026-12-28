//! Measurement invariance (checklist C1l): the same model fitted across groups with more and more parameters held
//! equal (configural, metric, scalar, strict), each compared with the one before by a likelihood-ratio (χ² difference)
//! test, as lavaan's lavTestLRT does, and by the change in CFI and RMSEA. With MLM or MLR the difference test is the
//! Satorra-Bentler (2001) scaled one, and CFI and RMSEA are the robust ones (with missing data, the FIML-corrected ones of
//! Zhang and Savalei, 2020, as lavaan reports them).
//!
//! With WLSMV the steps begin with the thresholds, in the order of Wu and Estabrook (2016), the difference test is the
//! scaled and shifted one of Satorra (2000), and CFI and RMSEA are the scaled ones. The theta parameterization is used
//! throughout, so that the strict step can hold the residual variances equal.
//!
//! Each step also has the score tests of its equality constraints, which say what to release for partial invariance.

use prismqda_stats::dist::chisq_sf;
use serde::{Deserialize, Serialize};

use super::{core, prepare, Estimator, Missing, Spec};
use crate::analysis::common::{self, *};
use crate::error::{Error, Result};
use crate::model::Dataset;
use crate::result::{Diagnostic, DiagnosticState, ResultBundle, Table};

pub const INVARIANCE: &str = "sem.invariance";
/// 2: with fixed observed predictors, the scaled (MLM, MLR) tests leave the predictors' own moments out, as lavaan.
/// 3: with MLR and missing data, CFI and RMSEA are the FIML-corrected robust ones (Zhang and Savalei 2020) rather than
/// the scaled ones.
/// 5: ordinal variables; score tests with every estimator.
pub const METHOD_VERSION: u32 = 5;

fn yes() -> bool {
    true
}

fn default_steps() -> Vec<String> {
    ORDINAL.iter().map(|s| s.0.to_string()).collect()
}

/// A step: its key, its label and what it holds equal.
type Step = (&'static str, &'static str, &'static [&'static str]);

const STEPS: [Step; 4] = [
    ("configural", "Configural", &[]),
    ("metric", "Metric (equal loadings)", &["loadings"]),
    ("scalar", "Scalar (equal loadings and intercepts)", &["loadings", "intercepts"]),
    ("strict", "Strict (equal loadings, intercepts and residual variances)", &["loadings", "intercepts", "residuals"]),
];

/// The steps for ordinal variables (Wu & Estabrook, 2016): the thresholds come first, because loadings and intercepts of
/// latent responses can be compared only once the thresholds that define their scale are equal.
const ORDINAL: [Step; 5] = [
    ("configural", "Configural", &[]),
    ("thresholds", "Equal thresholds", &["thresholds"]),
    ("metric", "Metric (equal thresholds and loadings)", &["thresholds", "loadings"]),
    ("scalar", "Scalar (equal thresholds, loadings and intercepts)", &["thresholds", "loadings", "intercepts"]),
    ("strict", "Strict (equal thresholds, loadings, intercepts and residual variances)", &["thresholds", "loadings", "intercepts", "residuals"]),
];

/// What kind of thing a parameter is, as a step names what it holds equal, and what to call it.
fn read(name: &str) -> Option<(&'static str, String)> {
    let bare: String = name.split_whitespace().collect();
    if let Some((f, x)) = bare.split_once("=~") {
        return Some(("loadings", format!("the loading of {x} on {f}")));
    }
    if let Some((a, b)) = bare.split_once("~~") {
        return Some(if a == b { ("residuals", format!("the residual variance of {a}")) } else { ("", format!("the covariance of {a} and {b}")) });
    }
    if let Some(x) = bare.strip_suffix("~1") {
        return Some(("intercepts", format!("the intercept of {x}")));
    }
    bare.split_once("|t").map(|(x, k)| ("thresholds", format!("threshold {k} of {x}")))
}

/// A parameter in words: "the intercept of x3" for "x3 ~1".
pub fn in_words(name: &str) -> String {
    read(name).map_or_else(|| name.to_string(), |r| r.1)
}

/// For the middle of a sentence, leaving the names of variables as they are written.
fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or_else(String::new, |f| f.to_lowercase().chain(c).collect())
}

/// A step's label, saying what it doesn't hold equal after all.
fn label_of(step: &Step, partial: &[String]) -> String {
    let free: Vec<String> = partial.iter().filter_map(|p| read(p)).filter(|r| step.2.contains(&r.0)).map(|r| r.1).collect();
    match free.len() {
        0 => step.1.to_string(),
        1 | 2 => format!("{}, except {})", step.1.trim_end_matches(')'), crate::apa::series(&free)),
        n => format!("{}, except {n} left free)", step.1.trim_end_matches(')')),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InvarianceSpec {
    pub model: String,
    pub group: String,
    #[serde(default = "default_steps")]
    pub steps: Vec<String>,
    /// Parameters left free across groups in every step (partial invariance), such as "x3 ~1".
    #[serde(default)]
    pub group_partial: Vec<String>,
    #[serde(default)]
    pub std_lv: bool,
    #[serde(default = "yes")]
    pub fixed_x: bool,
    #[serde(default)]
    pub estimator: Estimator,
    #[serde(default)]
    pub missing: Missing,
    /// With WLSMV, the ordinal variables (every outcome when empty).
    #[serde(default)]
    pub ordered: Vec<String>,
}

struct StepFit {
    step: &'static Step,
    chisq: f64,
    df: f64,
    c: Option<f64>,
    /// The χ² to show: the scaled one where there is one.
    shown: f64,
    /// The difference from the step before: Δχ², Δdf, p.
    diff: Option<(f64, f64, f64)>,
    cfi: f64,
    rmsea: f64,
    srmr: f64,
}

pub fn run(ds: &Dataset, spec: &InvarianceSpec) -> Result<ResultBundle> {
    let ordinal = spec.estimator == Estimator::Wlsmv;
    let known: &'static [Step] = if ordinal { &ORDINAL } else { &STEPS };
    if let Some(bad) = spec.steps.iter().find(|s| !ORDINAL.iter().any(|x| x.0 == s.as_str())) {
        return Err(Error::Invalid(format!("\"{bad}\" is not an invariance step; use configural, thresholds (ordinal variables only), metric, scalar or strict.")));
    }
    let mut steps: Vec<&'static Step> = known.iter().filter(|x| spec.steps.iter().any(|s| s == x.0)).collect();
    if steps.len() < 2 {
        return Err(Error::Invalid("Choose at least two invariance steps to compare.".into()));
    }
    let robust = spec.estimator != Estimator::Ml;
    let gname = ds.variable(&spec.group)?.display_name().to_string();
    let mut fits: Vec<StepFit> = Vec::new();
    let mut accounting = None;
    let mut fiml = false;
    // Whether any step fell back to the scaled CFI and RMSEA because its FIML-corrected ones couldn't be computed.
    let mut scaled_only = false;
    let mut failure = None;
    let mut labels = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    let mut before: Option<(super::model::Model, Vec<f64>, f64)> = None;
    // Score tests of each step's equality constraints, and the latent means of the model with equal
    // intercepts (PS-150).
    let mut scores: Vec<(&'static Step, Vec<super::ScoreTest>)> = Vec::new();
    let mut latent: Option<(String, Vec<(String, usize, f64, f64)>)> = None;
    let mut at = 0;
    while at < steps.len() {
        let step = steps[at];
        let (key, _, equal) = *step;
        at += 1;
        let s = Spec {
            ordered: spec.ordered.clone(),
            parameterization: super::Parameterization::Theta,
            model: spec.model.clone(),
            std_lv: spec.std_lv,
            fixed_x: spec.fixed_x,
            estimator: spec.estimator,
            missing: spec.missing,
            group: Some(spec.group.clone()),
            group_equal: equal.iter().map(|e| e.to_string()).collect(),
            group_partial: spec.group_partial.clone(),
            modindices: false,
            ..Spec::default()
        };
        let pr = prepare(ds, &s)?;
        fiml = pr.fiml;
        labels = pr.group_labels.clone();
        if ordinal && fits.is_empty() {
            // What the numbers of categories allow (Wu & Estabrook, 2016).
            let layout = super::ordinal::Layout::of(&pr.model);
            let most = layout.nt.iter().copied().max().unwrap_or(0);
            let binary = layout.nt.contains(&1);
            let had = steps.len();
            if binary {
                steps.retain(|s| s.0 != "thresholds" && s.0 != "metric" && !(s.0 == "strict" && layout.nt.iter().all(|k| *k == 1)));
                if steps.len() < had {
                    notes.push("Some of these variables have two categories, and with one threshold each their thresholds, loadings, intercepts and residual variances can't be tested apart: they are held equal together in the scalar step.".into());
                }
            } else if most <= 2 {
                steps.retain(|s| s.0 != "thresholds");
                if steps.len() < had {
                    notes.push("No variable has more than three categories, so equal thresholds alone can't be tested: any two sets of two thresholds can be brought to the same values. The metric step holds them equal with the loadings.".into());
                }
            }
        }
        let n = super::estimate::total_n(&pr.blocks);
        accounting.get_or_insert_with(|| pr.tally.clone().accounting(pr.total, n as usize));
        match core(&pr, &s) {
            Ok(c) => {
                let m = &c.m;
                let (cfi, rmsea) = match &m.scaled {
                    Some(sc) if sc.cfi_robust.is_finite() && sc.rmsea_robust.is_finite() => (sc.cfi_robust, sc.rmsea_robust),
                    Some(sc) if fiml => {
                        scaled_only = true;
                        (sc.cfi, sc.rmsea)
                    }
                    Some(sc) if ordinal => (sc.cfi, sc.rmsea),
                    Some(sc) => (sc.cfi_robust, sc.rmsea_robust),
                    None => (m.cfi, m.rmsea),
                };
                let c_factor = m.scaled.as_ref().map(|s| s.c);
                let diff = fits.last().map(|a| {
                    let ddf = m.df - a.df;
                    let d = match (&pr.ordinal, &before, a.c, c_factor) {
                        (Some(smp), Some((bm, bth, bx)), ..) => super::ordinal::difference((bm, bth, *bx), (&c.model, &c.fit.theta, m.chisq), smp).map_or(f64::NAN, |x| x.0),
                        (_, _, Some(ca), Some(cb)) => (m.chisq - a.chisq) / ((m.df * cb - a.df * ca) / ddf),
                        _ => m.chisq - a.chisq,
                    };
                    (d, ddf, if d.is_finite() && d >= 0.0 && ddf > 0.0 { chisq_sf(d, ddf) } else { f64::NAN })
                });
                fits.push(StepFit { step, chisq: m.chisq, df: m.df, c: c_factor, shown: m.scaled.as_ref().map_or(m.chisq, |s| s.chisq), diff, cfi, rmsea, srmr: m.srmr });
                if ordinal {
                    before = Some((c.model.clone(), c.fit.theta.clone(), m.chisq));
                }
                if !equal.is_empty() {
                    scores.push((step, super::score_tests(&c.model, &pr, &c.fit.theta)));
                }
                if equal.contains(&"intercepts") && latent.is_none() {
                    let p = c.model.p();
                    let means: Vec<(String, usize, f64, f64)> = c
                        .model
                        .params
                        .iter()
                        .filter(|q| q.op == "~1" && q.i >= p && q.group > 0)
                        .filter_map(|q| q.free.map(|k| (q.lhs.clone(), q.group, q.value, c.v[k][k].max(0.0).sqrt())))
                        .collect();
                    if !means.is_empty() {
                        latent = Some((label_of(step, &spec.group_partial), means));
                    }
                }
            }
            Err(why) => {
                failure = Some(format!("The {key} model could not be fitted. {why}"));
                break;
            }
        }
    }
    let kind = match (robust, fiml, scaled_only) {
        _ if ordinal => " CFI and RMSEA are the scaled ones.",
        (false, _, _) => "",
        (true, false, _) => " CFI and RMSEA are the robust ones.",
        (true, true, false) => " CFI and RMSEA are the robust ones; with missing data, the FIML-corrected ones of Zhang and Savalei (2020), as lavaan reports them.",
        (true, true, true) => " CFI and RMSEA are the scaled ones: the FIML-corrected robust ones of Zhang and Savalei (2020) could not be computed for every step.",
    };
    let note = format!(
        "Measurement invariance across {gname}: the model is fitted to each group with more parameters held equal at each step (as lavaan's group.equal), groups in order of first appearance in the data ({}).{} Each step is compared with the one before it by {}.{kind}{}{} Computed by Prism SEM.",
        labels.join(", "),
        if ordinal { " Estimation is by weighted least squares (WLSMV) on thresholds and polychoric correlations, in the theta parameterization, with the steps of Wu and Estabrook (2016)." } else { "" },
        if ordinal { "the scaled and shifted χ² difference test (Satorra, 2000; Asparouhov & Muthén, 2010)" } else if robust { "the Satorra-Bentler (2001) scaled χ² difference test" } else { "the χ² difference (likelihood-ratio) test" },
        if spec.group_partial.is_empty() { String::new() } else { format!(" Left free in every group (partial invariance): {}.", spec.group_partial.iter().map(|p| in_words(p)).collect::<Vec<_>>().join(", ")) },
        notes.iter().map(|n| format!(" {n}")).collect::<String>(),
    );
    let mut b = common::bundle(INVARIANCE, METHOD_VERSION, format!("Measurement Invariance: {gname}"), serde_json::to_value(spec).expect("a spec always serializes"), accounting.unwrap_or_default(), note);
    set_text(&mut b, "group.label", gname);
    set_text(&mut b, "group.name", &spec.group);
    set(&mut b, "robust", f64::from(u8::from(robust)));
    set(&mut b, "ordinal", f64::from(u8::from(ordinal)));
    set(&mut b, "groups", labels.len() as f64);
    for (g, l) in labels.iter().enumerate() {
        set_text(&mut b, format!("group.{}.label", g + 1), l.clone());
    }
    if let Some(f) = failure {
        fail(&mut b, f);
        return Ok(b);
    }
    let small = |v: f64| crate::apa::no_leading_zero(v, 3);
    let mut rows = Vec::new();
    for (k, s) in fits.iter().enumerate() {
        let key = format!("step.{}", k + 1);
        set_text(&mut b, format!("{key}.label"), label_of(s.step, &spec.group_partial));
        set_text(&mut b, format!("{key}.id"), s.step.0);
        for (f, v) in [("chisq", s.chisq), ("shown", s.shown), ("df", s.df), ("cfi", s.cfi), ("rmsea", s.rmsea), ("srmr", s.srmr)] {
            set(&mut b, format!("{key}.{f}"), v);
        }
        let mut row = vec![text(label_of(s.step, &spec.group_partial)), num(s.shown, 2), num(s.df, 0), text(small(s.cfi)), text(small(s.rmsea)), text(small(s.srmr))];
        let Some((dchisq, ddf, pv)) = s.diff else {
            row.extend([text(""), text(""), text(""), text(""), text("")]);
            rows.push(row);
            continue;
        };
        let a = &fits[k - 1];
        for (f, v) in [("dchisq", dchisq), ("ddf", ddf), ("p", pv), ("dcfi", s.cfi - a.cfi), ("drmsea", s.rmsea - a.rmsea)] {
            set(&mut b, format!("{key}.{f}"), v);
        }
        // The test and the change in CFI (Chen, 2007) together: they may disagree, and then neither settles it.
        let (rejected, drop) = (pv < 0.05, s.cfi - a.cfi < -0.010);
        set_text(&mut b, format!("{key}.verdict"), match (rejected, drop) {
            (false, false) => "holds",
            (true, true) => "fails",
            _ => "unclear",
        });
        row.extend([num(dchisq, 2), num(ddf, 0), if pv.is_finite() { common::p(pv) } else { text("") }, text(small(s.cfi - a.cfi)), text(small(s.rmsea - a.rmsea))]);
        rows.push(row);
    }
    set(&mut b, "steps", fits.len() as f64);
    b.tables.push(Table {
        id: "invariance".into(),
        title: "Measurement invariance".into(),
        columns: vec!["Model".into(), if robust { "Scaled χ²".into() } else { "χ²".into() }, "df".into(), "CFI".into(), "RMSEA".into(), "SRMR".into(), "Δχ²".into(), "Δdf".into(), "p".into(), "ΔCFI".into(), "ΔRMSEA".into()],
        rows,
        footnotes: vec![format!("Each model is compared with the one above it. A common supplement to the χ² difference test (which is sensitive to sample size) is the change in CFI: a drop of more than .010, with an RMSEA increase of more than .015, suggests the added equality constraints do not hold (Chen, 2007).{}", if ordinal { " Those cutoffs were worked out for continuous variables, so give the difference tests more weight here." } else { "" })],
    });
    for (step, tests) in &scores {
        let (key, _, equal) = **step;
        let label = label_of(step, &spec.group_partial);
        // What this step holds equal that the one before did not.
        let earlier: &[&str] = fits.iter().position(|f| f.step.0 == key).filter(|k| *k > 0).map_or(&[], |k| fits[k - 1].step.2);
        let mut sorted: Vec<&super::ScoreTest> = tests.iter().collect();
        sorted.sort_by(|a, c| c.chisq.total_cmp(&a.chisq));
        for (n, t) in sorted.iter().enumerate() {
            let group = labels.get(t.group).map_or("", String::as_str);
            let p = chisq_sf(t.chisq, 1.0);
            let field = format!("score.{key}.{}.{group}", t.name.replace(' ', ""));
            set(&mut b, field.clone(), t.chisq);
            set(&mut b, format!("{field}.p"), p);
            let field = format!("release.{key}.{}", n + 1);
            set_text(&mut b, format!("{field}.name"), t.name.clone());
            set_text(&mut b, format!("{field}.group"), group);
            set(&mut b, format!("{field}.new"), f64::from(u8::from(equal.contains(&t.kind) && !earlier.contains(&t.kind))));
            set(&mut b, format!("{field}.chisq"), t.chisq);
            set(&mut b, format!("{field}.p"), p);
            set(&mut b, format!("{field}.epc"), t.epc);
        }
        set(&mut b, format!("release.{key}.count"), sorted.len() as f64);
        let rows: Vec<_> = sorted.iter().take(20).map(|t| vec![text(t.name.clone()), text(labels.get(t.group).cloned().unwrap_or_default()), num(t.chisq, 2), common::p(chisq_sf(t.chisq, 1.0)), num(t.epc, 3)]).collect();
        if !rows.is_empty() {
            let mut footnotes = vec![format!("Tests of the step's equality constraints one at a time: the expected drop in χ² if one group's copy of the parameter were freed (the group compared with {}), and how far it would move. The largest point to the parameters to release for partial invariance. Up to 20, largest first.", labels.first().cloned().unwrap_or_default())];
            if robust && !ordinal {
                footnotes.push("These tests assume normal data; use them to order the parameters rather than for their exact p values.".into());
            }
            b.tables.push(Table {
                id: format!("score_{key}"),
                title: format!("Score tests: {}", lower_first(&label)),
                columns: vec!["Parameter".into(), "Group".into(), "χ²(1)".into(), "p".into(), "Expected change".into()],
                rows,
                footnotes,
            });
        }
    }
    if let Some((label, means)) = &latent {
        let mut rows = Vec::new();
        for (f, g, est, se) in means {
            let z = est / se;
            let pv = prismqda_stats::dist::norm_two_sided(z);
            let gl = labels.get(*g).cloned().unwrap_or_default();
            for (k, v) in [("est", *est), ("se", *se), ("z", z), ("p", pv)] {
                set(&mut b, format!("lmean.{f}.{gl}.{k}"), v);
            }
            rows.push(vec![text(f.clone()), text(gl), num(*est, 3), num(*se, 3), num(z, 2), common::p(pv)]);
        }
        b.tables.push(Table {
            id: "latent_means".into(),
            title: "Latent means".into(),
            columns: vec!["Factor".into(), "Group".into(), "Mean".into(), "SE".into(), "z".into(), "p".into()],
            rows,
            footnotes: vec![format!("From the {} model: each factor's mean in a group relative to {} (fixed at 0), comparable once loadings and intercepts are equal. Read them only if that step holds.", lower_first(label), labels.first().cloned().unwrap_or_default())],
        });
    }
    // Checks (PS-198): the configural model is the baseline, so it has to fit; then the first step whose CFI drops
    // by more than .010 (Chen, 2007) is where invariance stops holding.
    let first = &fits[0];
    let fits_ok = first.cfi >= 0.95 && first.rmsea <= 0.08;
    let said = format!("The {} model: CFI = {}, RMSEA = {}", first.step.1.to_lowercase(), small(first.cfi), small(first.rmsea));
    b.diagnostics.push(if fits_ok {
        Diagnostic { id: "baseline".into(), title: "Baseline fit".into(), state: DiagnosticState::NoConcernDetected, message: format!("{said}.") }
    } else {
        Diagnostic { id: "baseline".into(), title: "Baseline fit".into(), state: DiagnosticState::ReviewNeeded, message: format!("{said}. The first model fits poorly (CFI below .95 or RMSEA above .08), so the later steps are compared with a poor baseline. Improve the measurement model in each group first.") }
    });
    let drop = fits.windows(2).position(|w| w[1].cfi - w[0].cfi < -0.010);
    b.diagnostics.push(match drop {
        None => Diagnostic { id: "steps".into(), title: "Change in fit".into(), state: DiagnosticState::NoConcernDetected, message: format!("CFI drops by .010 or less at every step, so invariance holds through the {} model by Chen's (2007) criterion.", fits[fits.len() - 1].step.1.to_lowercase()) },
        Some(i) => Diagnostic { id: "steps".into(), title: "Change in fit".into(), state: DiagnosticState::ReviewNeeded, message: { let (a, z) = (fits[i].step.1.to_lowercase(), fits[i + 1].step.1.to_lowercase()); format!("CFI drops by {} from the {a} to the {z} model, more than .010 (Chen, 2007): invariance holds through the {a} model but not the {z} one. Free the parameters that differ (partial invariance) before comparing the groups on what the {z} model holds equal.", small(fits[i].cfi - fits[i + 1].cfi)) } },
    });
    Ok(b)
}
