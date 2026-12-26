//! How far the implied covariances are from the observed ones: raw, as correlations, and, for complete-data maximum
//! likelihood, standardized (the raw residual divided by its own standard error, so read like z).
//!
//! A small change E in the sample covariances moves a residual by E less what the estimates take up of it, which is linear
//! in E: tr(C·E), with C = (eᵢeⱼᵀ + eⱼeᵢᵀ)/2 − Σ_b (Δᵢⱼ V)_b · (n/2) Σ⁻¹ (∂Σ/∂θ_b) Σ⁻¹ and V the covariance of the estimates.
//! For normal data tr(C·E) has variance 2·tr(C S C S)/n. With a mean structure the sample means move the estimates too,
//! and in a multiple-group model so do the other groups. What fixed predictors contribute is known, so it is left out.

use super::estimate::places;
use super::model::{Implied, Model};
use crate::analysis::linalg::{invert, mul as matmul, transpose, Mat};

pub struct Residuals {
    pub observed: Mat,
    pub implied: Mat,
    pub raw: Mat,
    pub correlation: Mat,
    /// Standard error of each raw residual; NaN where it isn't defined (a residual that is always zero).
    pub se: Option<Mat>,
}

/// The residuals of every group. `observed` has each group's covariances and `n` its size; `v` is the covariance of the
/// estimates, when standard errors are wanted.
pub fn all(model: &Model, th: &[f64], observed: &[Mat], n: &[f64], v: Option<&Mat>) -> Option<Vec<Residuals>> {
    let p = model.p();
    let implied: Vec<_> = (0..model.groups).map(|g| model.implied_full(g, th)).collect::<Option<_>>()?;
    let se = v.and_then(|v| standard_errors(model, &implied, observed, n, v));
    Some(
        implied
            .iter()
            .enumerate()
            .map(|(g, im)| {
                let s = &observed[g];
                // On the scale of the observed ones, which matters for ordinal variables only.
                let implied: Mat = (0..p).map(|i| (0..p).map(|j| im.full[i][j] * im.scale[i] * im.scale[j]).collect()).collect();
                let raw = (0..p).map(|i| (0..p).map(|j| s[i][j] - implied[i][j]).collect()).collect();
                let correlation = (0..p)
                    .map(|i| (0..p).map(|j| if i == j { 0.0 } else { s[i][j] / (s[i][i] * s[j][j]).sqrt() - implied[i][j] / (implied[i][i] * implied[j][j]).sqrt() }).collect())
                    .collect();
                Residuals { observed: s.clone(), implied, raw, correlation, se: se.as_ref().map(|x| x[g].clone()) }
            })
            .collect(),
    )
}

fn standard_errors(model: &Model, implied: &[Implied], observed: &[Mat], n: &[f64], v: &Mat) -> Option<Vec<Mat>> {
    let (p, k) = (model.p(), v.len());
    let places = places(model);
    // For each group and parameter: ∂Σ, and how the parameter's score moves with the covariances and with the means.
    let mut ds = Vec::new();
    let mut by_cov = Vec::new();
    let mut by_mean = Vec::new();
    for (g, im) in implied.iter().enumerate() {
        let inv = invert(&(0..p).map(|i| im.full[i][..p].to_vec()).collect::<Mat>())?;
        let (mut d, mut c, mut m) = (Vec::new(), Vec::new(), Vec::new());
        for set in &places {
            let (mut dc, mut dm) = (vec![vec![0.0; p]; p], vec![0.0; p]);
            set.iter().filter(|pl| pl.group == g).for_each(|pl| im.derivative(pl, p, &mut dc, &mut dm));
            let mut w = matmul(&matmul(&inv, &dc), &inv);
            w.iter_mut().flatten().for_each(|x| *x *= n[g] / 2.0);
            m.push(inv.iter().map(|r| n[g] * r.iter().zip(&dm).map(|(a, b)| a * b).sum::<f64>()).collect::<Vec<f64>>());
            c.push(w);
            d.push(dc);
        }
        ds.push(d);
        by_cov.push(c);
        by_mean.push(m);
    }
    // The regression of every variable on the fixed predictors, whose moments don't vary.
    let x = &model.xvars;
    let known: Vec<Option<(Mat, Mat)>> = observed
        .iter()
        .map(|s| {
            if x.is_empty() {
                return Some(None);
            }
            let sxx: Mat = x.iter().map(|&a| x.iter().map(|&b| s[a][b]).collect()).collect();
            let six: Mat = (0..p).map(|i| x.iter().map(|&b| s[i][b]).collect()).collect();
            Some(Some((matmul(&six, &invert(&sxx)?), sxx)))
        })
        .collect::<Option<_>>()?;
    let trace_cscs = |c: &Mat, s: &Mat| {
        let a = matmul(c, s);
        (0..a.len()).map(|i| (0..a.len()).map(|j| a[i][j] * a[j][i]).sum::<f64>()).sum::<f64>()
    };
    let quad = |d: &[f64], s: &Mat| d.iter().zip(s).map(|(a, r)| a * r.iter().zip(d).map(|(b, c)| b * c).sum::<f64>()).sum::<f64>();
    let mut out = vec![vec![vec![f64::NAN; p]; p]; model.groups];
    for g in 0..model.groups {
        for i in 0..p {
            for j in 0..=i {
                if x.contains(&i) && x.contains(&j) {
                    continue;
                }
                let pull: Vec<f64> = (0..k).map(|b| (0..k).map(|a| ds[g][a][i][j] * v[a][b]).sum()).collect();
                let mut var = 0.0;
                for h in 0..model.groups {
                    let mut c = vec![vec![0.0; p]; p];
                    let mut d = vec![0.0; p];
                    for b in (0..k).filter(|&b| pull[b] != 0.0) {
                        for (r, w) in c.iter_mut().zip(&by_cov[h][b]) {
                            r.iter_mut().zip(w).for_each(|(a, w)| *a -= pull[b] * w);
                        }
                        d.iter_mut().zip(&by_mean[h][b]).for_each(|(a, w)| *a -= pull[b] * w);
                    }
                    if h == g {
                        c[i][j] += 0.5;
                        c[j][i] += 0.5;
                    }
                    let mut own = 2.0 * trace_cscs(&c, &observed[h]) + quad(&d, &observed[h]);
                    if let Some((b, sxx)) = &known[h] {
                        let bt = transpose(b);
                        let dx: Vec<f64> = bt.iter().map(|r| r.iter().zip(&d).map(|(a, b)| a * b).sum()).collect();
                        own -= 2.0 * trace_cscs(&matmul(&matmul(&bt, &c), b), sxx) + quad(&dx, sxx);
                    }
                    var += own / n[h];
                }
                // A residual the model always reproduces has no spread.
                if var > 1e-9 * (observed[g][i][i] * observed[g][j][j] + observed[g][i][j].powi(2)) / n[g] {
                    out[g][i][j] = var.sqrt();
                    out[g][j][i] = var.sqrt();
                }
            }
        }
    }
    Some(out)
}
