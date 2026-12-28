//! The template writer (GUIDE-07): one APA-style paragraph per result, filled only from the result's named fields, so the
//! text can never disagree with the tables. A result that may not be interpreted gets no paragraph.

use crate::analysis::sem;
use crate::apa::*;
use crate::result::ResultBundle;

/// The paragraph for a result, or None when the result may not be interpreted.
pub fn paragraph(r: &ResultBundle) -> Option<String> {
    if !r.is_ok() {
        return None;
    }
    match r.method_id.as_str() {
        sem::SEM => sem_paragraph(r),
        sem::invariance::INVARIANCE => invariance_paragraph(r),
        _ => None,
    }
    // Added here once for every paragraph, so a template never writes it itself.
    .map(|text| group_digits(&(text + &exclusion_sentence(r))))
}

/// Thousands separators where APA style wants them, added once for every paragraph: a sample size after *N* = or
/// *n* = (1,182), and a number with decimals of 1,000 or more (70,023.11). Other whole numbers (a seed, a year, a
/// number of resamples a template already wrote) are left as they are.
pub fn group_digits(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len() + 8);
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let starts = c.is_ascii_digit() && (i == 0 || !(chars[i - 1].is_ascii_alphanumeric() || chars[i - 1] == '.' || chars[i - 1] == ',' || chars[i - 1] == '_'));
        if !starts {
            out.push(c);
            i += 1;
            continue;
        }
        let mut j = i;
        while j < chars.len() && chars[j].is_ascii_digit() {
            j += 1;
        }
        let int: String = chars[i..j].iter().collect();
        let decimal = j + 1 < chars.len() && chars[j] == '.' && chars[j + 1].is_ascii_digit();
        let before: String = chars[..i].iter().rev().take(6).collect::<Vec<_>>().into_iter().rev().collect();
        let sample = before.ends_with("*N* = ") || before.ends_with("*n* = ");
        // Not part of a name or code such as x1000 or 2026-12-12.
        let joined = j < chars.len() && (chars[j].is_ascii_alphabetic() || chars[j] == '-' || chars[j] == '_');
        if int.len() >= 4 && (decimal || sample) && !joined {
            for (k, d) in int.chars().enumerate() {
                if k > 0 && (int.len() - k) % 3 == 0 {
                    out.push(',');
                }
                out.push(d);
            }
        } else {
            out.push_str(&int);
        }
        i = j;
        if decimal {
            // Copy the decimals as they are.
            out.push('.');
            i += 1;
            while i < chars.len() && chars[i].is_ascii_digit() {
                out.push(chars[i]);
                i += 1;
            }
        }
    }
    out
}

fn sem_paragraph(r: &ResultBundle) -> Option<String> {
    if r.text("estimator") == Some("Bayes") {
        let s = &r.settings;
        // LOOIC (with its standard error) where the run has it; earlier results have DIC and WAIC only.
        let ics = match (r.number("fit.looic"), r.number("fit.se_loo")) {
            (Some(l), Some(se)) => format!("DIC = {}, WAIC = {}, and LOOIC = {} (*SE* = {})", num(r.number("fit.dic")?, 2), num(r.number("fit.waic")?, 2), num(l, 2), num(se, 2)),
            _ => format!("DIC = {}, and WAIC = {}", num(r.number("fit.dic")?, 2), num(r.number("fit.waic")?, 2)),
        };
        let mut text = format!(
            "A Bayesian structural equation model was estimated with {} (*N* = {}; {} chains of {} draws after {} of warm-up{}). The posterior predictive *p* was {}, {ics}; the largest PSRF was {}{}.",
            // Priors changed from blavaan's defaults are named (PS-173).
            if ["prior_paths", "prior_intercepts", "prior_sd_rate"].iter().any(|k| s.get(*k).is_some_and(|v| !v.is_null())) {
                format!(
                    "normal(0, {}) priors on loadings and paths, normal(0, {}) on intercepts and gamma(1, {}) on standard deviations",
                    s["prior_paths"].as_f64().unwrap_or(10.0),
                    s["prior_intercepts"].as_f64().unwrap_or(32.0),
                    s["prior_sd_rate"].as_f64().unwrap_or(0.5)
                )
            } else {
                "blavaan's default priors".to_string()
            },
            r.number("n")? as usize,
            s["chains"].as_u64()?,
            s["samples"].as_u64()?,
            s["burnin"].as_u64()?,
            // The seed makes the draws reproducible (PS-173).
            s["seed"].as_u64().map_or(String::new(), |v| format!(", seed {v}")),
            no_leading_zero(r.number("fit.ppp")?, 3),
            num(r.number("rhat.max")?, 3),
            // Results made before the effective sample size was reported have none.
            r.number("ess.min").map_or(String::new(), |e| format!(" and the smallest effective sample size {}", num(e.round(), 0)))
        );
        if let (Some(bad), Some(kt)) = (r.number("loo.k.bad"), r.number("loo.k.threshold")) {
            if bad >= 1.0 {
                let cases = if bad == 1.0 { "1 case".to_string() } else { format!("{} cases", bad as usize) };
                text += &format!(" The Pareto *k* of {cases} exceeded {}, so LOOIC may be unreliable.", no_leading_zero(kt, 2));
            }
        }
        let count = r.number("par.count")? as usize;
        let loads: Vec<f64> = (1..=count).filter(|k| r.text(&format!("par.{k}.label")).is_some_and(|l| l.contains(" =~ "))).filter_map(|k| r.number(&format!("par.{k}.std"))).collect();
        if !loads.is_empty() {
            let (lo, hi) = loads.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(*v), b.max(*v)));
            text += &format!(" Posterior means of the standardized loadings ranged from {} to {}.", no_leading_zero(lo, 2), no_leading_zero(hi, 2));
        }
        return Some(text);
    }
    let n = r.number("n")? as usize;
    let dfv = r.number("fit.df")?;
    let what = match r.title.as_str() {
        "Confirmatory Factor Analysis" => "A confirmatory factor analysis",
        "Path Analysis" => "A path analysis",
        "Latent Growth Model" => "A latent growth model",
        "Two-Level Structural Equation Model" => "A two-level structural equation model",
        _ => "A structural equation model",
    };
    let fiml = r.number("fiml") == Some(1.0);
    let est = r.text("estimator").unwrap_or("ML");
    let mut text = if est == "WLSMV" {
        format!("{what} of the ordinal indicators was estimated by diagonally weighted least squares on their polychoric correlations, with robust standard errors and the mean- and variance-adjusted χ² (WLSMV; *N* = {n}).")
    } else {
        format!(
        "{what} was estimated by {}maximum likelihood{}{} (*N* = {n}{}).",
        if fiml { "full-information " } else { "" },
        if fiml { ", which uses every case under the assumption that values are missing at random" } else { "" },
        match est {
            "MLM" => ", with Satorra-Bentler robust standard errors and scaled χ²",
            "MLR" => ", with robust standard errors and the Yuan-Bentler scaled χ²",
            _ => "",
        },
        r.number("clusters").map(|g| format!(" in {} clusters", g as usize)).unwrap_or_default()
    )
    };
    let labels: Vec<&str> = (1..=r.number("groups").unwrap_or(0.0) as usize).filter_map(|g| r.text(&format!("group.{g}.label"))).collect();
    if !labels.is_empty() {
        let list = |k: &str| -> Vec<String> { r.settings.get(k).and_then(serde_json::Value::as_array).into_iter().flatten().filter_map(|v| v.as_str()).map(str::to_string).collect() };
        let equal: Vec<String> = list("group_equal").iter().map(|k| sem::kind_words(k).to_string()).collect();
        let free: Vec<String> = list("group_partial").iter().map(|p| sem::invariance::in_words(p)).collect();
        text += &format!(
            " It was fitted to {} groups at once ({}), with {}.",
            labels.len(),
            series(&labels.iter().enumerate().map(|(g, l)| format!("{l}, *n* = {}", r.number(&format!("group.{}.n", g + 1)).unwrap_or(0.0) as usize)).collect::<Vec<_>>()).replace(", and ", "; and "),
            if equal.is_empty() { "nothing held equal between them".to_string() } else { format!("equal {}{}", series(&equal), if free.is_empty() { String::new() } else { format!(" except for {}", series(&free)) }) }
        );
    }
    if dfv > 0.0 && r.number("fit.chisq.scaled").is_some() {
        let s = |k: &str| r.number(k).map(|v| no_leading_zero(v, 3));
        // With missing data, the FIML-corrected robust indices when they were computed (else the scaled ones).
        let fiml_robust = fiml && est != "WLSMV" && r.number("fit.cfi.robust").is_some_and(f64::is_finite);
        let scaled_only = (fiml && !fiml_robust) || est == "WLSMV";
        let (cfi, tli, rmsea, kind) = if scaled_only { (s("fit.cfi.scaled")?, s("fit.tli.scaled")?, s("fit.rmsea.scaled")?, "scaled") } else { (s("fit.cfi.robust")?, s("fit.tli.robust")?, s("fit.rmsea.robust")?, "robust") };
        let ci = if let (true, Some(lo), Some(hi)) = (est == "WLSMV", s("fit.rmsea.ci.lower.scaled"), s("fit.rmsea.ci.upper.scaled")) { format!(", 90% CI [{lo}, {hi}]") } else if scaled_only { String::new() } else { format!(", 90% CI [{}, {}]", s("fit.rmsea.ci.lower.robust")?, s("fit.rmsea.ci.upper.robust")?) };
        text += &format!(
            " The scaled χ² test {} exact fit, χ²({}) = {}, *p* {}; {kind} CFI = {cfi}, {kind} TLI = {tli}, {kind} RMSEA = {rmsea}{ci}, SRMR = {}.",
            if r.number("fit.pvalue.scaled")? < 0.05 { "rejected" } else { "did not reject" },
            df(dfv),
            num(r.number("fit.chisq.scaled")?, 2),
            p_clause(r.number("fit.pvalue.scaled")?),
            no_leading_zero(r.number("fit.srmr")?, 3)
        );
        if fiml_robust {
            text += " The robust indices are the FIML-corrected ones of Zhang and Savalei (2020).";
        }
    } else if dfv > 0.0 {
        text += &format!(
            " The χ² test {} exact fit, χ²({}) = {}, *p* {}; CFI = {}, TLI = {}, RMSEA = {}, 90% CI [{}, {}], SRMR = {}.",
            if r.number("fit.pvalue")? < 0.05 { "rejected" } else { "did not reject" },
            df(dfv),
            num(r.number("fit.chisq")?, 2),
            p_clause(r.number("fit.pvalue")?),
            no_leading_zero(r.number("fit.cfi")?, 3),
            no_leading_zero(r.number("fit.tli")?, 3),
            no_leading_zero(r.number("fit.rmsea")?, 3),
            no_leading_zero(r.number("fit.rmsea.lower")?, 3),
            no_leading_zero(r.number("fit.rmsea.upper")?, 3),
            no_leading_zero(r.number("fit.srmr")?, 3)
        );
    } else {
        text += " The model was just identified (*df* = 0), so it fits the data exactly and its fit can't be tested.";
    }
    let count = r.number("par.count")? as usize;
    let loadings: Vec<f64> = (1..=count).filter(|k| r.text(&format!("par.{k}.label")).is_some_and(|l| l.contains(" =~ "))).filter_map(|k| r.number(&format!("par.{k}.std"))).collect();
    let growth = r.title == "Latent Growth Model";
    if growth {
        // The loadings are the times of measurement; what a growth model is for is where growth starts and how fast it goes.
        let label = |k: usize| r.text(&format!("par.{k}.label")).unwrap_or("");
        let at = |k: usize, what: &str| r.number(&format!("par.{k}.{what}")).filter(|v| v.is_finite());
        let latent = |n: &str| (1..=count).any(|k| label(k).split_once(" =~ ").is_some_and(|(f, _)| f == n));
        let predicted = (1..=count).any(|k| label(k).split_once(" ~ ").is_some_and(|(y, _)| latent(y)));
        let means: Vec<String> = (1..=count)
            .filter_map(|k| {
                let f = label(k).strip_suffix(" ~1").filter(|f| latent(f))?;
                Some(format!("{} for {f} (*SE* = {}, *p* {})", num(at(k, "est")?, 2), num(at(k, "se")?, 2), p_clause(at(k, "p")?)))
            })
            .collect();
        let spreads: Vec<String> = (1..=count)
            .filter_map(|k| {
                let (a, b) = label(k).split_once(" ~~ ")?;
                (a == b && latent(a)).then_some(())?;
                Some(format!("{} for {a} (*SE* = {}, *p* {})", num(at(k, "est")?, 2), num(at(k, "se")?, 2), p_clause(at(k, "p")?)))
            })
            .collect();
        if !means.is_empty() {
            text += &format!(" The {} was {}.", if predicted { "intercept" } else { "mean" }, series(&means));
        }
        if !spreads.is_empty() {
            text += &format!(" The {}variance was {}.", if predicted { "residual " } else { "" }, series(&spreads));
        }
    } else if !loadings.is_empty() {
        let (lo, hi) = loadings.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(*v), b.max(*v)));
        text += &format!(" Standardized loadings ranged from {} to {}.", no_leading_zero(lo, 2), no_leading_zero(hi, 2));
    }
    let omegas: Vec<String> = (1..=count)
        .filter_map(|k| r.text(&format!("par.{k}.label")).and_then(|l| l.split_once(" =~ ").map(|x| x.0.to_string())))
        .fold(Vec::new(), |mut v, f| {
            if !v.contains(&f) {
                v.push(f);
            }
            v
        })
        .into_iter()
        .flat_map(|f| {
            // In each group, when there are several.
            let one = |tag: String, of: String| Some(format!("{} ({of})", no_leading_zero(r.number(&format!("rel.omega.{tag}"))?, 2)));
            match labels.is_empty() {
                true => vec![one(f.clone(), f)],
                false => labels.iter().map(|g| one(format!("{g}:{f}"), format!("{f}, {g}"))).collect(),
            }
        })
        .flatten()
        .collect();
    if let (Some(name), Some(kind)) = (r.text("general.name"), r.text("general.kind")) {
        // The reliability of a total score, and how much of it is one thing.
        let tags: Vec<(String, String)> = if labels.is_empty() { vec![(name.to_string(), String::new())] } else { labels.iter().map(|g| (format!("{g}:{name}"), format!(" in {g}"))).collect() };
        let said: Vec<String> = tags
            .iter()
            .filter_map(|(t, at)| {
                let v = |f: &str| r.number(&format!("general.{t}.{f}")).map(|v| no_leading_zero(v, 2));
                Some(format!("{}{at}, of which the {} factor {name} accounts for {}", v("omega")?, if kind == "bifactor" { "general" } else { "higher-order" }, v("omega_h")?))
            })
            .collect();
        if !said.is_empty() {
            text += &format!(" The reliability of the total score (ω) was {}.", said.join("; "));
        }
    }
    if !omegas.is_empty() && r.text("general.kind") != Some("bifactor") {
        text += &format!(" Composite reliability (ω) was {}.", series(&omegas));
    }
    if let Some(reps) = r.number("boot.resamples") {
        text += &format!(" Standard errors and confidence intervals are from {} bootstrap resamples.", reps as usize);
    }
    let mut paths = Vec::new();
    for k in 1..=count {
        let Some(label) = r.text(&format!("par.{k}.label")) else { continue };
        let Some((y, x)) = label.split_once(" ~ ") else { continue };
        let (Some(beta), Some(pv)) = (r.number(&format!("par.{k}.std")), r.number(&format!("par.{k}.p"))) else { continue };
        // A path that appears at both levels (or in several groups) says which one it is (PS-151).
        let at = r.text(&format!("par.{k}.group")).map(|g| format!("{g}, ")).unwrap_or_default();
        paths.push(format!("{x} → {y} ({at}β = {}, *p* {})", no_leading_zero(beta, 2), p_clause(pv)));
    }
    if !paths.is_empty() {
        text += &format!(" Standardized paths: {}.", series(&paths));
    }
    // Defined parameters, such as indirect effects, with their intervals (Monte Carlo or bootstrap ones when
    // the run had either).
    let level = r.settings.get("level").and_then(serde_json::Value::as_f64).unwrap_or(0.95);
    let mut defined = Vec::new();
    let drawn = r.number("mc.draws").is_some();
    let end = |k: usize, which: &str| drawn.then(|| r.number(&format!("par.{k}.mc.{which}"))).flatten().or_else(|| r.number(&format!("par.{k}.{which}")));
    for k in 1..=count {
        let Some(label) = r.text(&format!("par.{k}.label")) else { continue };
        let Some((d, _)) = label.split_once(" := ") else { continue };
        let (Some(e), Some(lo), Some(hi)) = (r.number(&format!("par.{k}.est")), end(k, "lower"), end(k, "upper")) else { continue };
        defined.push(format!("{d} = {}, {}", num(e, 2), ci(level, lo, hi, 2)));
    }
    if !defined.is_empty() {
        text += &format!(" Defined effects{}: {}.", if drawn { ", with Monte Carlo intervals" } else { "" }, series(&defined));
    }
    Some(text)
}

fn invariance_paragraph(r: &ResultBundle) -> Option<String> {
    let steps = r.number("steps")? as usize;
    let mut parts = Vec::new();
    for k in 2..=steps {
        let key = format!("step.{k}");
        let id = r.text(&format!("{key}.id"))?;
        let pv = r.number(&format!("{key}.p")).unwrap_or(f64::NAN);
        if !pv.is_finite() {
            parts.push(format!("{} could not be tested against the step before", if id == "thresholds" { "equal thresholds".into() } else { format!("{id} invariance") }));
            continue;
        }
        parts.push(format!(
            "{} {} (Δχ²({}) = {}, *p* {}; ΔCFI = {}, ΔRMSEA = {})",
            if id == "thresholds" { "the equality of thresholds was".into() } else { format!("{id} invariance was") },
            // The same verdict as the step's own: when the test and the change in CFI disagree, neither settles it.
            match (r.text(&format!("{key}.verdict")), pv < 0.05) {
                (Some("unclear"), true) => "left unclear, because the test was significant but CFI fell by no more than .010",
                (Some("unclear"), false) => "left unclear, because the test was not significant but CFI fell by more than .010",
                (_, true) => "rejected",
                (_, false) => "not rejected",
            },
            df(r.number(&format!("{key}.ddf"))?),
            num(r.number(&format!("{key}.dchisq"))?, 2),
            p_clause(pv),
            no_leading_zero(r.number(&format!("{key}.dcfi"))?, 3),
            no_leading_zero(r.number(&format!("{key}.drmsea"))?, 3)
        ));
    }
    Some(format!(
        "Measurement invariance across {} was tested with increasingly constrained models{}{}. The configural model fit with CFI = {} and RMSEA = {}. Judged by the χ² difference test against the preceding model and the change in CFI, {}.",
        // The variable's name, with its label in quotes when that differs: a label such as "Where the developer
        // works" doesn't read as the object of "across" (PS-151).
        match (r.text("group.name"), r.text("group.label")?) {
            (Some(name), label) if name != label => format!("the groups of {name} (\"{label}\")"),
            (_, label) => label.to_string(),
        },
        match (r.number("robust"), r.number("ordinal")) {
            (_, Some(1.0)) => ", estimated by weighted least squares (WLSMV) on the ordinal items (scaled χ² difference tests; scaled fit indices)",
            (Some(1.0), _) => " (scaled χ² difference tests; robust fit indices)",
            _ => "",
        },
        {
            let free: Vec<String> = r.settings.get("group_partial").and_then(serde_json::Value::as_array).into_iter().flatten().filter_map(|v| v.as_str()).map(sem::invariance::in_words).collect();
            if free.is_empty() { String::new() } else { format!(", with {} left free to differ (partial invariance)", series(&free)) }
        },
        no_leading_zero(r.number("step.1.cfi")?, 3),
        no_leading_zero(r.number("step.1.rmsea")?, 3),
        series(&parts)
    ))
}
