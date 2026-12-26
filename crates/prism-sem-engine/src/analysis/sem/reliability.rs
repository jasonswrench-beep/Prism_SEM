//! Reliability and validity of the measured factors, by group.
//!
//! Composite reliability is the share of a sum score's variance that a factor accounts for: ω = (Σλ)²ψ / Var(Σx), with the
//! observed variance below the line (McDonald, 1999). For ordinal indicators the sum is of the answers as given, not of
//! the latent responses, so both variances go through the thresholds (Green & Yang, 2009): the covariance of two answers
//! whose latent responses correlate ρ is Σ_c Σ_d [Φ₂(τ_c, τ_d; ρ) − Φ(τ_c)Φ(τ_d)].
//!
//! Where one general factor runs through the indicators of several narrower ones (a bifactor model), or sits above them (a
//! second-order model), ω counts everything the factors explain together and ω hierarchical only what the general one
//! does (Zinbarg, Revelle, Yovel & Li, 2005; Reise, 2012), with the explained common variance and the percentage of
//! uncontaminated correlations (Rodriguez, Reise & Haviland, 2016).

use prismqda_stats::dist::norm_cdf;

use super::model::{Implied, Model};
use super::ordinal::{bvn_cdf, Sample, Stat};
use super::{Prepared, Spec};
use crate::analysis::common::*;
use crate::analysis::linalg::Mat;
use crate::apa::no_leading_zero;
use crate::result::{ResultBundle, Table};

struct Factor {
    name: String,
    at: usize,
    items: Vec<usize>,
    /// Every loading fixed: a growth model's intercept or slope describes change, not a measured construct (PS-151).
    fixed: bool,
}

/// What a scale score is made of in one group.
struct Scores<'a> {
    observed: &'a Mat,
    scale: &'a [f64],
    /// The thresholds of each observed variable (none: continuous).
    tau: Vec<Vec<f64>>,
}

impl<'a> Scores<'a> {
    fn new(observed: &'a Mat, im: &'a Implied, sample: Option<&Sample>) -> Self {
        let mut tau = vec![Vec::new(); observed.len()];
        if let Some(s) = sample {
            for (st, v) in s.layout.stats.iter().zip(&s.s) {
                if let Stat::Threshold(i, _) = st {
                    tau[*i].push(*v);
                }
            }
        }
        Scores { observed, scale: &im.scale, tau }
    }

    /// The share of the variance of the items' sum that `common` (a covariance of the items, or of their latent
    /// responses) stands for. None for a sum of ordinal and continuous items.
    fn share(&self, items: &[usize], common: &dyn Fn(usize, usize) -> f64) -> Option<f64> {
        let ordinal = items.iter().filter(|&&i| !self.tau[i].is_empty()).count();
        if ordinal > 0 && ordinal < items.len() {
            return None;
        }
        let answers = |i: usize, j: usize, r: f64| -> f64 {
            let (a, b) = (&self.tau[i], &self.tau[j]);
            a.iter().map(|x| b.iter().map(|y| (if r >= 1.0 - 1e-12 { norm_cdf(x.min(*y)) } else { bvn_cdf(*x, *y, r) }) - norm_cdf(*x) * norm_cdf(*y)).sum::<f64>()).sum()
        };
        let (mut top, mut bottom) = (0.0, 0.0);
        for &i in items {
            for &j in items {
                let c = common(i, j);
                if ordinal == 0 {
                    top += c;
                    bottom += self.observed[i][j];
                } else {
                    top += answers(i, j, c * self.scale[i] * self.scale[j]);
                    bottom += answers(i, j, if i == j { 1.0 } else { self.observed[i][j] });
                }
            }
        }
        Some(top / bottom)
    }
}

/// A factor behind several others: what it is, the narrower ones, and whether it sits above them.
struct General {
    at: usize,
    parts: Vec<usize>,
    second_order: bool,
}

fn general(factors: &[Factor], model: &Model) -> Option<General> {
    let p = model.p();
    // Second order: its indicators are factors with indicators of their own.
    for (li, _) in model.lat.iter().enumerate() {
        let f = p + li;
        let below: Vec<usize> = model.params.iter().filter(|q| q.group == 0 && q.op == "=~" && q.j == f).map(|q| q.i).collect();
        let parts: Vec<usize> = below.iter().filter_map(|b| factors.iter().position(|x| x.at == *b)).collect();
        if parts.len() >= 2 && parts.len() == below.len() {
            return Some(General { at: f, parts, second_order: true });
        }
    }
    // Bifactor: its items take in those of at least two others, which it does not covary with.
    for f in factors {
        let parts: Vec<usize> = (0..factors.len()).filter(|&k| factors[k].at != f.at && factors[k].items.iter().all(|i| f.items.contains(i))).collect();
        let apart = |k: usize| !model.params.iter().any(|q| q.op == "~~" && (q.free.is_some() || q.value != 0.0) && ((q.i == f.at && q.j == factors[k].at) || (q.j == f.at && q.i == factors[k].at)));
        if parts.len() >= 2 && parts.iter().all(|&k| factors[k].items.len() < f.items.len() && apart(k)) {
            return Some(General { at: f.at, parts, second_order: false });
        }
    }
    None
}

pub fn tables(b: &mut ResultBundle, model: &Model, pr: &Prepared, th: &[f64], spec: &Spec, glabel: &dyn Fn(usize) -> String) {
    let p = model.p();
    if spec.growth {
        return;
    }
    let factors: Vec<Factor> = model
        .lat
        .iter()
        .enumerate()
        .filter_map(|(li, name)| {
            let own: Vec<_> = model.params.iter().filter(|q| q.group == 0 && q.op == "=~" && q.j == p + li && q.i < p).collect();
            (own.len() >= 2).then(|| Factor { name: name.clone(), at: p + li, items: own.iter().map(|q| q.i).collect(), fixed: own.iter().all(|q| q.free.is_none()) })
        })
        .collect();
    let measured: Vec<&Factor> = factors.iter().filter(|f| !f.fixed).collect();
    let multi = model.groups > 1;
    let (mut rel_rows, mut gen_rows) = (Vec::new(), Vec::new());
    let mut left_out = false;
    let whole = general(&factors, model);
    for g in 0..model.groups {
        let Some(im) = model.implied_full(g, th) else { continue };
        let s = &pr.h1.cov[g];
        let sample = pr.ordinal.as_ref().map(|x| &x[g]);
        let scores = Scores::new(s, &im, sample);
        let mut load = vec![vec![0.0; model.t()]; model.t()];
        for q in model.params.iter().filter(|q| q.group == g && q.op == "=~") {
            load[q.i][q.j] = q.free.map_or(q.value, |k| th[k]);
        }
        let tag = |n: &str| if multi { format!("{}:{n}", glabel(g)) } else { n.to_string() };
        let small = |v: Option<f64>| v.filter(|v| v.is_finite()).map_or(text(""), |v| num(v, 3));
        for f in &measured {
            let vf = im.full[f.at][f.at];
            let omega = scores.share(&f.items, &|i, j| load[i][f.at] * load[j][f.at] * vf);
            // Sums of ordinal and continuous items, and thresholds that shift with predictors, have no such ω.
            let omega = omega.filter(|_| model.xvars.is_empty() || f.items.iter().all(|&i| scores.tau[i].is_empty()));
            left_out |= omega.is_none();
            let ave = f.items.iter().map(|&i| (load[i][f.at] * im.scale[i]).powi(2)).sum::<f64>() * vf / f.items.iter().map(|&i| s[i][i]).sum::<f64>();
            if let Some(o) = omega {
                set(b, format!("rel.omega.{}", tag(&f.name)), o);
            }
            set(b, format!("rel.ave.{}", tag(&f.name)), ave);
            let mut row = vec![text(f.name.clone())];
            if multi {
                row.push(text(glabel(g)));
            }
            row.extend([small(omega), num(ave, 3), num(ave.sqrt(), 3)]);
            rel_rows.push(row);
        }
        if measured.len() >= 2 && whole.is_none() {
            htmt(b, &measured, s, &tag, if multi { format!(".{}", g + 1) } else { String::new() }, if multi { format!(", {}", glabel(g)) } else { String::new() });
        }
        if let Some(w) = &whole {
            let all: Vec<usize> = {
                let mut v: Vec<usize> = w.parts.iter().flat_map(|&k| factors[k].items.iter().copied()).collect();
                if let Some(f) = factors.iter().find(|f| f.at == w.at) {
                    v.extend(&f.items);
                }
                v.sort_unstable();
                v.dedup();
                v
            };
            let vg = im.full[w.at][w.at];
            // An item's loading on the general factor: its own, or through the narrower factor.
            let gen: Vec<f64> = (0..p).map(|i| if w.second_order { w.parts.iter().map(|&k| load[i][factors[k].at] * load[factors[k].at][w.at]).sum() } else { load[i][w.at] }).collect();
            let common = |i: usize, j: usize| im.full[i][j] - im.s[i][j];
            let by_general = |i: usize, j: usize| gen[i] * gen[j] * vg;
            let name = model.name_of(w.at).to_string();
            let mut line = |label: String, key: String, items: &[usize], is_whole: bool| {
                let omega = scores.share(items, &common);
                let of_general = scores.share(items, &by_general);
                // Standardized, so items with larger variances don't count for more.
                let (cs, es) = items.iter().fold((0.0, 0.0), |(c, e), &i| (c + common(i, i) / im.full[i][i], e + by_general(i, i) / im.full[i][i]));
                let ecv = es / cs;
                let n = items.len() as f64;
                let inside: f64 = w.parts.iter().map(|&k| factors[k].items.len() as f64).map(|m| m * (m - 1.0) / 2.0).sum();
                let puc = is_whole.then(|| 1.0 - inside / (n * (n - 1.0) / 2.0));
                for (f, v) in [("omega", omega), ("omega_h", of_general), ("ecv", Some(ecv)), ("puc", puc)] {
                    if let Some(v) = v {
                        set(b, format!("general.{key}.{f}"), v);
                    }
                }
                let mut row = vec![text(label)];
                if multi {
                    row.push(text(glabel(g)));
                }
                let rest = omega.zip(of_general).map(|(a, b)| a - b);
                row.extend([small(omega), small(of_general), small(if is_whole { None } else { rest }), small(Some(ecv)), small(puc)]);
                gen_rows.push(row);
            };
            line(format!("{name} (all items)"), tag(&name), &all, true);
            for &k in &w.parts {
                line(factors[k].name.clone(), tag(&factors[k].name), &factors[k].items, false);
            }
            set_text(b, "general.name", name);
            set_text(b, "general.kind", if w.second_order { "second-order" } else { "bifactor" });
        }
    }
    let with_group = |first: &str, rest: &[&str]| {
        let mut c = vec![first.to_string()];
        if multi {
            c.push("Group".into());
        }
        c.extend(rest.iter().map(|s| s.to_string()));
        c
    };
    if !rel_rows.is_empty() {
        let mut footnotes = vec![if pr.ordinal.is_some() {
            "ω is the reliability of the sum of the items as answered, worked out through their thresholds (Green & Yang, 2009). AVE (average variance extracted) is the mean squared standardized loading, for the latent responses, as semTools' compRelSEM and AVE. Common guidelines: ω ≥ .70 and AVE ≥ .50 (Fornell & Larcker, 1981); discriminant validity when √AVE exceeds the factor's correlations with other factors.".to_string()
        } else {
            "ω = (Σλ)²·Var(factor) / the variance of the sum of the indicators (observed); AVE (average variance extracted) = Σλ²·Var(factor) / the sum of the indicators' observed variances, as semTools' compRelSEM and AVE. Common guidelines: ω ≥ .70 and AVE ≥ .50 (Fornell & Larcker, 1981); discriminant validity when √AVE exceeds the factor's correlations with other factors.".to_string()
        }];
        if left_out {
            footnotes.push("No ω is given for a factor with both ordinal and continuous indicators, or for ordinal indicators when the model has observed predictors.".into());
        }
        if whole.as_ref().is_some_and(|w| !w.second_order) {
            footnotes.push("In a bifactor model each ω here is the share of its own factor alone. The next table takes the factors together.".into());
        }
        b.tables.push(Table { id: "reliability".into(), title: "Composite reliability and convergent validity".into(), columns: with_group("Factor", &["Composite reliability (ω)", "AVE", "√AVE"]), rows: rel_rows, footnotes });
    }
    if !gen_rows.is_empty() {
        b.tables.push(Table {
            id: "general".into(),
            title: "The general factor and the rest".into(),
            columns: with_group("Score", &["ω (all factors)", "ω hierarchical (general)", "Rest of ω", "Explained common variance", "Uncontaminated correlations"]),
            rows: gen_rows,
            footnotes: vec!["Each row is a sum of items. ω counts what all the factors explain of its variance, ω hierarchical what the general factor explains (Zinbarg et al., 2005; Reise, 2012). Explained common variance is the general factor's share of what the items have in common, and uncontaminated correlations are those between items of different narrower factors. With an ω hierarchical above .80, or both of the last two above .70, the total score can be read as mostly one thing (Rodriguez, Reise & Haviland, 2016).".into()],
        });
    }
}

/// The heterotrait-monotrait ratios of one group.
fn htmt(b: &mut ResultBundle, factors: &[&Factor], s: &Mat, tag: &dyn Fn(&str) -> String, id: String, of: String) {
    let r = |i: usize, j: usize| (s[i][j] / (s[i][i] * s[j][j]).sqrt()).abs();
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let gmean = |v: &[f64]| (v.iter().map(|x| x.ln()).sum::<f64>() / v.len() as f64).exp();
    let within = |set: &[usize]| -> Vec<f64> { set.iter().enumerate().flat_map(|(a, &i)| set[a + 1..].iter().map(move |&j| (i, j))).map(|(i, j)| r(i, j)).collect() };
    let mut rows = Vec::new();
    for (a, fa) in factors.iter().enumerate() {
        let mut row = vec![text(fa.name.clone())];
        for fb in factors.iter().take(a) {
            let hetero: Vec<f64> = fb.items.iter().flat_map(|&i| fa.items.iter().map(move |&j| (i, j))).map(|(i, j)| r(i, j)).collect();
            let (wa, wb) = (within(&fa.items), within(&fb.items));
            let plain = mean(&hetero) / (mean(&wa) * mean(&wb)).sqrt();
            let geometric = gmean(&hetero) / (gmean(&wa) * gmean(&wb)).sqrt();
            set(b, format!("rel.htmt.{}.{}", tag(&fb.name), fa.name), plain);
            set(b, format!("rel.htmt2.{}.{}", tag(&fb.name), fa.name), geometric);
            row.push(text(format!("{} ({})", no_leading_zero(geometric, 2), no_leading_zero(plain, 2))));
        }
        row.push(text("—"));
        row.resize_with(factors.len() + 1, || text(""));
        rows.push(row);
    }
    let mut columns = vec!["Factor".to_string()];
    columns.extend(factors.iter().map(|x| x.name.clone()));
    b.tables.push(Table {
        id: format!("htmt{id}"),
        title: format!("Discriminant validity: heterotrait-monotrait ratios{of}"),
        columns,
        rows,
        footnotes: vec!["HTMT2 (geometric means; Roemer, Schuberth & Henseler, 2021), with the original HTMT (arithmetic means; Henseler, Ringle & Sarstedt, 2015) in parentheses, from the absolute correlations of the indicators. Values below .85 (or .90 for conceptually close factors) suggest discriminant validity.".into()],
    });
}
