//! Data screening before estimation: missing values, each variable's distribution, multivariate normality (Mardia,
//! 1970), and multivariate outliers by Mahalanobis distance.

use serde::{Deserialize, Serialize};

use super::common::{numeric, Slot};
use super::linalg::{invert, Mat};
use crate::error::{Error, Result};
use crate::model::Dataset;
use prismqda_stats::dist::{chisq_sf, norm_two_sided};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VariableScreen {
    pub name: String,
    pub n: usize,
    pub missing: usize,
    pub mean: f64,
    pub sd: f64,
    /// Bias-adjusted skewness and excess kurtosis (G1 and G2).
    pub skewness: f64,
    pub kurtosis: f64,
    /// Its values hardly differ: all the same, or a spread under a ten-thousandth of its size.
    pub near_constant: bool,
    /// Beyond the usual limits for maximum likelihood, |skewness| over 2 or |kurtosis| over 7 (West, Finch & Curran, 1995).
    pub non_normal: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Mardia {
    pub skewness: f64,
    pub skewness_chisq: f64,
    pub skewness_df: f64,
    pub skewness_p: f64,
    pub kurtosis: f64,
    pub kurtosis_z: f64,
    pub kurtosis_p: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Outlier {
    /// The case's row in the data, from 1.
    pub row: usize,
    pub d2: f64,
    pub p: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Screening {
    pub cases: usize,
    pub complete: usize,
    pub variables: Vec<VariableScreen>,
    /// None when there are too few complete cases or the variables are linearly dependent.
    pub mardia: Option<Mardia>,
    /// Complete cases whose squared Mahalanobis distance has p < .001, farthest first.
    pub outliers: Vec<Outlier>,
    /// Why the multivariate checks were not made.
    pub note: Option<String>,
}

fn describe(name: &str, col: &[Slot<f64>]) -> VariableScreen {
    let x: Vec<f64> = col.iter().filter_map(|s| s.value()).collect();
    let n = x.len() as f64;
    let mean = x.iter().sum::<f64>() / n;
    let m = |k: i32| x.iter().map(|v| (v - mean).powi(k)).sum::<f64>() / n;
    let (m2, m3, m4) = (m(2), m(3), m(4));
    let sd = (m2 * n / (n - 1.0)).sqrt();
    let near_constant = x.len() < 2 || sd <= 1e-4 * mean.abs().max(1e-8);
    let (skewness, kurtosis) = if near_constant || n < 4.0 {
        (f64::NAN, f64::NAN)
    } else {
        let g1 = m3 / m2.powf(1.5);
        let g2 = m4 / (m2 * m2) - 3.0;
        (g1 * (n * (n - 1.0)).sqrt() / (n - 2.0), (n - 1.0) / ((n - 2.0) * (n - 3.0)) * ((n + 1.0) * g2 + 6.0))
    };
    VariableScreen { name: name.into(), n: x.len(), missing: col.len() - x.len(), mean, sd, skewness, kurtosis, near_constant, non_normal: skewness.abs() > 2.0 || kurtosis.abs() > 7.0 }
}

pub fn run(ds: &Dataset, variables: &[String]) -> Result<Screening> {
    if variables.is_empty() {
        return Err(Error::Invalid("Choose at least one variable to screen.".into()));
    }
    let cols: Vec<Vec<Slot<f64>>> = variables.iter().map(|v| numeric(ds, v)).collect::<Result<_>>()?;
    let screens: Vec<VariableScreen> = variables.iter().zip(&cols).map(|(v, c)| describe(v, c)).collect();
    let cases = ds.n_rows();
    let rows: Vec<(usize, Vec<f64>)> = (0..cases).filter_map(|r| cols.iter().map(|c| c[r].value()).collect::<Option<Vec<f64>>>().map(|v| (r + 1, v))).collect();
    let (n, p) = (rows.len(), variables.len());
    let mut out = Screening { cases, complete: n, variables: screens, mardia: None, outliers: Vec::new(), note: None };
    if n <= p + 1 {
        out.note = Some(format!("Multivariate checks need more complete cases than variables; there are {n} complete cases for {p} variables."));
        return Ok(out);
    }
    let nf = n as f64;
    let mean: Vec<f64> = (0..p).map(|j| rows.iter().map(|r| r.1[j]).sum::<f64>() / nf).collect();
    let dev: Vec<Vec<f64>> = rows.iter().map(|r| r.1.iter().zip(&mean).map(|(x, m)| x - m).collect()).collect();
    let cov: Mat = (0..p).map(|i| (0..p).map(|j| dev.iter().map(|d| d[i] * d[j]).sum::<f64>() / nf).collect()).collect();
    // Scaled to correlations first, so variables on very different scales don't look dependent.
    let s: Vec<f64> = (0..p).map(|i| cov[i][i].sqrt()).collect();
    let cor: Mat = (0..p).map(|i| (0..p).map(|j| cov[i][j] / (s[i] * s[j])).collect()).collect();
    let Some(w) = (if s.iter().all(|v| *v > 0.0) { invert(&cor) } else { None }) else {
        out.note = Some("Multivariate checks could not be made: a variable is constant, or is a linear combination of others.".into());
        return Ok(out);
    };
    let z: Vec<Vec<f64>> = dev.iter().map(|d| d.iter().zip(&s).map(|(x, s)| x / s).collect()).collect();
    let wz: Vec<Vec<f64>> = z.iter().map(|d| (0..p).map(|i| (0..p).map(|j| w[i][j] * d[j]).sum()).collect()).collect();
    let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
    let (mut b1, mut b2) = (0.0, 0.0);
    for i in 0..n {
        let own = dot(&z[i], &wz[i]);
        b2 += own * own;
        b1 += own.powi(3);
        for j in 0..i {
            b1 += 2.0 * dot(&z[i], &wz[j]).powi(3);
        }
        // Distances use the usual covariance (divisor n − 1).
        let d2 = own * (nf - 1.0) / nf;
        let pv = chisq_sf(d2, p as f64);
        if pv < 0.001 {
            out.outliers.push(Outlier { row: rows[i].0, d2, p: pv });
        }
    }
    out.outliers.sort_by(|a, b| b.d2.total_cmp(&a.d2));
    let pf = p as f64;
    let (b1, b2) = (b1 / (nf * nf), b2 / nf);
    let (chi, df) = (nf * b1 / 6.0, pf * (pf + 1.0) * (pf + 2.0) / 6.0);
    let zk = (b2 - pf * (pf + 2.0)) / (8.0 * pf * (pf + 2.0) / nf).sqrt();
    out.mardia = Some(Mardia { skewness: b1, skewness_chisq: chi, skewness_df: df, skewness_p: chisq_sf(chi, df), kurtosis: b2, kurtosis_z: zk, kurtosis_p: norm_two_sided(zk) });
    Ok(out)
}
