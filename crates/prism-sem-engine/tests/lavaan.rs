//! Every model in reference/cases.json, fitted by the engine and compared with lavaan (reference/reference.json, made by
//! make_reference.R): each estimate, standard error and standardized estimate, each fit measure, R² and, for plain ML,
//! the modification indices and standardized residuals. Then what doesn't fit that table: invariance tests, fitting to a
//! matrix, screening, effects and Monte Carlo intervals, and models that aren't identified.
//!
//! The specification asks for estimates to five decimal places, standard errors and fit measures to four. A difference
//! under half a unit in that place counts as agreement.

use std::path::PathBuf;

use prism_sem_engine::analysis::sem::{self, compare, matrix::{self, MatrixData}};
use prism_sem_engine::analysis::screening;
use prism_sem_engine::import::read_file;
use prism_sem_engine::result::Status;
use serde_json::Value;

const EST: f64 = 0.5e-5;
const SE: f64 = 0.5e-4;
const FIT: f64 = 0.5e-4;

fn read(file: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(dir().join(file)).unwrap()).unwrap()
}

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join("reference")
}

/// The name the engine gives a lavaan fit measure.
fn field(m: &str) -> String {
    match m {
        "npar" => "npar".into(),
        "rmsea.ci.lower" => "fit.rmsea.lower".into(),
        "rmsea.ci.upper" => "fit.rmsea.upper".into(),
        m => format!("fit.{m}"),
    }
}

/// What the engine doesn't report: with FIML and plain ML, and with ordinal data, lavaan's versions of the "robust"
/// indices; and with ordinal data lavaan's fixed scale factors and zero means.
fn not_reported(spec: &Value, key: &str) -> bool {
    let (ord, fiml) = (spec["estimator"] == "wlsmv", spec["missing"] == "fiml" && spec["estimator"].is_null());
    // The interval of the scaled RMSEA is given with ordinal data only; the others have the robust one.
    !ord && key.starts_with("rmsea.") && key.ends_with(".scaled") && key != "rmsea.scaled" || (ord || fiml) && key.ends_with(".robust") || ord && (key.contains("~*~") || key.contains("~1"))
}

fn check(case: &Value, want: &Value) -> (usize, Vec<String>) {
    let ds = read_file(&dir().join(case["data"].as_str().unwrap())).unwrap().0;
    let b = match sem::run(&ds, &serde_json::from_value(case["spec"].clone()).unwrap()) {
        Ok(b) => b,
        Err(e) => return (0, vec![e.to_string()]),
    };
    if b.status != Status::Ok {
        return (0, vec![format!("not estimated: {:?}", b.status)]);
    }
    let (mut n, mut bad) = (0, Vec::new());
    let mut close = |what: String, got: Option<f64>, want: f64, tol: f64| {
        n += 1;
        // A statistic in the hundreds or thousands is held to the same number of significant digits instead.
        if !got.is_some_and(|g| (g - want).abs() <= tol * (want.abs() / 100.0).max(1.0)) {
            bad.push(format!("{what}: {got:?}, lavaan {want}"));
        }
    };
    let labels: Vec<String> = (1..=b.number("par.count").unwrap() as usize)
        .map(|k| {
            let l = b.text(&format!("par.{k}.label")).unwrap().replace(' ', "");
            b.text(&format!("par.{k}.group")).map_or(l.clone(), |g| format!("{g}:{l}"))
        })
        .collect();
    for (par, v) in want["par"].as_object().unwrap() {
        if not_reported(&case["spec"], par) {
            continue;
        }
        let k = labels.iter().position(|l| l == par || l.split_once(":=").is_some_and(|(d, _)| par.starts_with(&format!("{d}:="))));
        for (f, tol) in [("est", EST), ("std", EST), ("se", SE), ("stdse", SE)] {
            // lavaan gives a fixed parameter a standard error of 0; the engine gives it none.
            if let Some(w) = v[f].as_f64().filter(|w| f == "est" || f == "std" || *w > 1e-8) {
                close(format!("{par} {f}"), k.and_then(|k| b.number(&format!("par.{}.{f}", k + 1))), w, tol);
            }
        }
    }
    for (m, v) in want["fit"].as_object().unwrap() {
        if !not_reported(&case["spec"], m) {
            close(m.clone(), b.number(&field(m)), v.as_f64().unwrap(), FIT);
        }
    }
    for (y, v) in want["r2"].as_object().unwrap() {
        close(format!("R² {y}"), b.number(&format!("r2.{y}")), v.as_f64().unwrap(), FIT);
    }
    if let Some(mi) = want["mi"].as_object() {
        // The engine lists the larger indices, so the comparison starts from its list.
        for k in 1..=b.number("mi.count").unwrap_or(0.0) as usize {
            let l = b.text(&format!("mi.{k}.label")).unwrap().replace(' ', "");
            if let Some(w) = mi.get(&l) {
                for f in ["mi", "epc"] {
                    close(format!("{f} {l}"), b.number(&format!("mi.{k}.{f}")), w[f].as_f64().unwrap(), FIT);
                }
            }
        }
    }
    for (pair, w) in want["residual_z"].as_object().into_iter().flatten() {
        // The table holds the lower triangle, in the engine's order of the variables.
        if let Some(got) = b.number(&format!("residual_z.{pair}")) {
            close(format!("standardized residual {pair}"), Some(got), w.as_f64().unwrap(), FIT);
        }
    }
    (n, bad)
}

#[test]
fn every_reference_model_agrees_with_lavaan() {
    let (cases, reference) = (read("cases.json"), read("reference.json"));
    let cases = cases.as_array().unwrap();
    assert!(cases.len() >= 30, "the specification asks for at least thirty models");
    let (mut total, mut failed) = (0, Vec::new());
    for case in cases {
        let id = case["id"].as_str().unwrap();
        let (n, bad) = check(case, &reference["cases"][id]);
        eprintln!("{id}: {} of {n} values agree", n - bad.len().min(n));
        total += n;
        failed.extend(bad.into_iter().map(|b| format!("{id}: {b}")));
    }
    eprintln!("{} models, {total} values", cases.len());
    assert!(failed.is_empty(), "{} of {total} values differ:\n{}", failed.len(), failed.join("\n"));
}

const THREE: &str = "visual =~ w1 + w2 + w3\nverbal =~ w4 + w5 + w6\nspeed =~ w7 + w8 + w9";

fn data(file: &str) -> prism_sem_engine::Dataset {
    read_file(&dir().join(file)).unwrap().0
}

fn spec<T: serde::de::DeserializeOwned>(v: Value) -> T {
    serde_json::from_value(v).unwrap()
}

fn near(what: &str, got: f64, want: &Value, tol: f64) {
    let want = want.as_f64().unwrap();
    assert!((got - want).abs() <= tol * want.abs().max(1.0), "{what}: {got}, R {want}");
}

#[test]
fn invariance_steps_agree_with_lavaan() {
    let (ds, r) = (data("factors.csv"), read("reference.json"));
    for est in ["ml", "mlr"] {
        let b = sem::invariance::run(&ds, &spec(serde_json::json!({ "model": THREE, "group": "site", "estimator": est }))).unwrap();
        for k in 0..3 {
            let want = &r["invariance"][est][k];
            for f in ["dchisq", "ddf", "p"] {
                near(&format!("{est} step {} {f}", k + 2), b.number(&format!("step.{}.{f}", k + 2)).unwrap(), &want[f], 0.5e-4);
            }
        }
    }
}

#[test]
fn ordinal_invariance_agrees_with_lavaan() {
    let (ds, r) = (data("factors_ordinal.csv"), read("reference.json"));
    let run = |model: &str, more: Value| {
        let mut s = serde_json::json!({ "model": model, "group": "site", "estimator": "wlsmv" });
        s.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        sem::invariance::run(&ds, &spec(s)).unwrap()
    };
    let b = run(THREE, serde_json::json!({}));
    assert_eq!(b.number("steps"), Some(5.0));
    for k in 0..4 {
        let want = &r["invariance"]["wlsmv"][k];
        for f in ["dchisq", "ddf", "p"] {
            near(&format!("step {} {f}", k + 2), b.number(&format!("step.{}.{f}", k + 2)).unwrap(), &want[f], 0.5e-4);
        }
    }
    let scores = r["ordinal_scores"].as_object().unwrap();
    assert!(scores.len() > 30);
    for (name, want) in scores {
        near(name, b.number(&format!("score.scalar.{name}.South")).unwrap(), want, 0.5e-3);
    }
    let strict = &r["strict_scores"]["w5~~w5"];
    near("w5~~w5", b.number("score.strict.w5~~w5.South").unwrap(), strict, 0.5e-3);
    // Identifying the factors by their variances changes nothing but makes every loading testable.
    let c = run(THREE, serde_json::json!({ "std_lv": true }));
    assert!((b.number("step.4.dchisq").unwrap() - c.number("step.4.dchisq").unwrap()).abs() < 1e-5);
    assert!(b.number("score.scalar.visual=~w1.South").is_none() && c.number("score.scalar.visual=~w1.South").is_some());
    // Two or three categories leave out the steps that can't be tested.
    let b = run("one =~ b1 + b2 + b3 + b4", serde_json::json!({}));
    assert_eq!((b.number("steps"), b.text("step.2.id")), (Some(2.0), Some("scalar")));
}

#[test]
fn reliability_agrees_with_r() {
    let r = &read("reference.json")["reliability"];
    let run = |file: &str, s: Value| sem::run(&data(file), &spec(s)).unwrap();
    let b = run("factors_ordinal.csv", serde_json::json!({ "model": THREE, "estimator": "wlsmv" }));
    for f in ["visual", "verbal", "speed"] {
        near(f, b.number(&format!("rel.omega.{f}")).unwrap(), &r["ordinal"]["omega"][f], 1e-5);
        near(f, b.number(&format!("rel.ave.{f}")).unwrap(), &r["ordinal"]["ave"][f], 1e-5);
    }
    near("htmt", b.number("rel.htmt.visual.verbal").unwrap(), &r["ordinal"]["htmt"], 1e-5);
    let b = run("factors.csv", serde_json::json!({ "model": THREE, "group": "site" }));
    near("a group", b.number("rel.omega.South:speed").unwrap(), &r["groups"]["speed"], 1e-5);
    let cases = read("cases.json");
    let case = |id: &str| cases.as_array().unwrap().iter().find(|c| c["id"] == id).unwrap()["spec"].clone();
    let b = run("bifactor.csv", case("bifactor"));
    for (got, want) in [("g.omega", "omega"), ("g.omega_h", "omega_h"), ("g.ecv", "ecv"), ("g.puc", "puc"), ("h1.omega", "h1"), ("h1.omega_h", "h1_general")] {
        near(got, b.number(&format!("general.{got}")).unwrap(), &r["bifactor"][want], 1e-5);
    }
    let b = run("factors.csv", case("higher_order"));
    assert_eq!(b.text("general.kind"), Some("second-order"));
    for f in ["omega", "omega_h"] {
        near(f, b.number(&format!("general.g.{f}")).unwrap(), &r["second_order"][f], 1e-5);
    }
}

#[test]
fn model_comparisons_agree_with_lavaan() {
    let (ds, r) = (data("factors.csv"), read("reference.json"));
    let nested = [THREE.to_string(), format!("{THREE}\nvisual ~~ 0*speed"), format!("{THREE}\nvisual ~~ 0*speed\nverbal ~~ 0*speed\nw4 ~~ v*w4\nw6 ~~ v*w6")];
    let fit = |m: &str, est: &str| sem::run(&ds, &spec(serde_json::json!({ "model": m, "estimator": est }))).unwrap();
    for est in ["ml", "mlr", "mlm"] {
        let fits: Vec<_> = nested.iter().map(|m| fit(m, est)).collect();
        // The order they are given in doesn't matter.
        let b = compare::run(&[("C".into(), &fits[2]), ("A".into(), &fits[0]), ("B".into(), &fits[1])], None).unwrap();
        assert_eq!(b.text("model.2.name"), Some("B"));
        for k in 0..2 {
            for f in ["chisq", "df", "p"] {
                near(&format!("{est} difference {} {f}", k + 1), b.number(&format!("diff.{}.{f}", k + 1)).unwrap(), &r["compared"][est][k][f], 0.5e-4);
            }
        }
    }
    // With ordinal variables the test fits the models again, whatever order their variables come in.
    let ds2 = data("factors_ordinal.csv");
    let o = |m: &str| sem::run(&ds2, &spec(serde_json::json!({ "model": m, "estimator": "wlsmv" }))).unwrap();
    let turned = "speed =~ w7 + w8 + w9\nverbal =~ w4 + w5 + w6\nvisual =~ w1 + w2 + w3\nvisual ~~ 0*speed\nverbal ~~ 0*speed";
    let b = compare::run(&[("A".into(), &o(THREE)), ("B".into(), &o(turned))], Some(&ds2)).unwrap();
    for f in ["chisq", "df", "p"] {
        near(&format!("ordinal difference {f}"), b.number(&format!("diff.1.{f}")).unwrap(), &r["compared"]["wlsmv"][f], 0.5e-4);
    }
    // Models of other variables, or fitted another way, get no test.
    let (a, other) = (fit(THREE, "ml"), fit("visual =~ w1 + w2 + w3 + w4", "ml"));
    let b = compare::run(&[("A".into(), &a), ("B".into(), &other)], None).unwrap();
    assert!(b.number("diff.1.chisq").is_none() && b.tables[0].footnotes[0].contains("can't be compared"));
    let b = compare::run(&[("A".into(), &a), ("B".into(), &fit(&nested[1], "mlr"))], None).unwrap();
    assert!(b.number("diff.1.chisq").is_none());
}

#[test]
fn a_published_matrix_gives_the_results_of_the_cases() {
    let r = &read("reference.json")["matrix"];
    let list = |v: &Value| -> Vec<f64> { v.as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect() };
    let mut m = MatrixData {
        variables: (1..=9).map(|k| format!("w{k}")).collect(),
        matrix: r["cor"].as_array().unwrap().iter().map(list).collect(),
        sds: Some(list(&r["sds"])),
        means: Some(list(&r["means"])),
        n: r["n"].as_u64().unwrap() as usize,
    };
    let s: sem::Spec = spec(serde_json::json!({ "model": THREE, "meanstructure": true }));
    let b = matrix::run(&m, &s).unwrap();
    near("chi-square", b.number("fit.chisq").unwrap(), &r["chisq"], 1e-7);
    let mut n = 0;
    for k in 1..=b.number("par.count").unwrap() as usize {
        let want = &r["par"][b.text(&format!("par.{k}.label")).unwrap().replace(' ', "")];
        near("estimate", b.number(&format!("par.{k}.est")).unwrap(), &want["est"], EST);
        if let Some(se) = b.number(&format!("par.{k}.se")) {
            near("standard error", se, &want["se"], SE);
            n += 1;
        }
    }
    assert_eq!(n, 30);
    // The lower triangle alone says the same.
    let whole = m.matrix.clone();
    m.matrix = whole.iter().enumerate().map(|(i, r)| r[..=i].to_vec()).collect();
    assert_eq!(matrix::run(&m, &s).unwrap().number("fit.chisq"), b.number("fit.chisq"));
    // Typing errors and requests that need cases are explained.
    let mut wrong = m.clone();
    wrong.matrix = whole;
    wrong.matrix[1][0] += 0.1;
    assert!(matrix::run(&wrong, &s).unwrap_err().to_string().contains("isn't symmetric"));
    let robust: sem::Spec = spec(serde_json::json!({ "model": THREE, "estimator": "mlr" }));
    assert!(matrix::run(&m, &robust).unwrap_err().to_string().contains("needs the cases themselves"));
}

#[test]
fn a_pasted_matrix_is_read() {
    let want = (vec!["a".to_string(), "b".into()], vec![vec![1.0], vec![-0.5, 1.0]]);
    assert_eq!(matrix::parse("a b\n1\n\u{2212}.5 1").unwrap(), want);
    assert_eq!(matrix::parse("a, 1.0\nb, -.50, 1.00\n").unwrap(), want);
    assert!(matrix::parse("a b\n1\n.5 x").unwrap_err().to_string().contains("isn't a number"));
}

#[test]
fn screening_agrees_with_r() {
    let r = &read("reference.json")["screening"];
    let names: Vec<String> = ["u1", "u2", "u3", "v1", "v2", "v3"].iter().map(|s| s.to_string()).collect();
    let s = screening::run(&data("skewed.csv"), &names).unwrap();
    for v in &s.variables {
        near("skewness", v.skewness, &r["skewness"][&v.name], 1e-9);
        near("kurtosis", v.kurtosis, &r["kurtosis"][&v.name], 1e-9);
    }
    let m = s.mardia.unwrap();
    near("Mardia skewness", m.skewness, &r["b1"], 1e-9);
    near("its p", m.skewness_p, &r["b1_p"], 1e-9);
    near("Mardia kurtosis", m.kurtosis, &r["b2"], 1e-9);
    near("its z", m.kurtosis_z, &r["z"], 1e-9);
    let rows: Vec<u64> = s.outliers.iter().map(|o| o.row as u64).collect();
    assert!(!rows.is_empty());
    assert_eq!(serde_json::json!(rows), r["outlier_rows"]);
    near("largest distance", s.outliers[0].d2, &r["outlier_d2"][0], 1e-9);
}

#[test]
fn effects_and_their_intervals() {
    let ds = data("paths.csv");
    let b = sem::run(&ds, &spec(serde_json::json!({ "model": "m ~ a*x + w\ny ~ b*m + c*x\nab := a*b\ntotal := c + a*b", "monte_carlo": 200_000 }))).unwrap();
    let find = |from: &str, to: &str| (1..=b.number("effect.count").unwrap() as usize).find(|k| b.text(&format!("effect.{k}.from")) == Some(from) && b.text(&format!("effect.{k}.to")) == Some(to)).unwrap();
    let k = find("x", "y");
    let par = |name: &str, f: &str| (1..=b.number("par.count").unwrap() as usize).find(|k| b.text(&format!("par.{k}.label")).unwrap().starts_with(name)).and_then(|k| b.number(&format!("par.{k}.{f}"))).unwrap();
    // The effects worked out from the paths are those written by hand with := (which are compared with lavaan above).
    for (kind, label) in [("indirect", "ab :="), ("total", "total :=")] {
        for f in ["est", "se"] {
            assert!((b.number(&format!("effect.{k}.{kind}.{f}")).unwrap() - par(label, f)).abs() < 1e-9, "{kind} {f}");
        }
    }
    let want = &read("reference.json")["monte_carlo"];
    near("lower", par("ab :=", "mc.lower"), &want[0], 0.002);
    near("upper", par("ab :=", "mc.upper"), &want[1], 0.002);
    // A model with no mediation has no table of effects.
    let b = sem::run(&ds, &spec(serde_json::json!({ "model": "y ~ x + m" }))).unwrap();
    assert!(b.number("effect.count").is_none());
}

#[test]
fn a_model_that_is_not_identified_says_which_parameters() {
    let ds = data("factors.csv");
    let run = |m: &str| sem::run(&ds, &spec(serde_json::json!({ "model": m }))).unwrap();
    let reason = |m: &str| match run(m).status {
        Status::Failed { reason } => reason,
        s => panic!("{m}: {s:?}"),
    };
    // Two indicators and nothing else: four parameters, three moments.
    let r = reason("f =~ w1 + w2");
    assert!(r.contains("4 free parameters") && r.contains("only 3 variances") && r.contains("f =~ w2"), "{r}");
    // Enough moments in all, but one factor without a scale: only that factor's parameters are named.
    let r = reason(&THREE.replace("=~ w1", "=~ NA*w1"));
    assert!(r.contains("visual =~ w1") && r.contains("visual ~~ visual") && !r.contains("verbal =~ w5") && r.contains("at least one of them"), "{r}");
    // Two indicators are enough when the factor covaries with another.
    assert_eq!(run("f =~ w1 + w2\ng =~ w4 + w5 + w6").status, Status::Ok);
}
