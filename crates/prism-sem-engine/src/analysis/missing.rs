//! The saturated model's moments with missing data, by the EM algorithm.

use super::linalg::{invert, Mat};

pub fn em(rows: &[Vec<Option<f64>>], p: usize) -> Option<(Vec<f64>, Mat)> {
    let n = rows.len() as f64;
    let mut mu: Vec<f64> = (0..p).map(|j| { let v: Vec<f64> = rows.iter().filter_map(|r| r[j]).collect(); v.iter().sum::<f64>() / v.len() as f64 }).collect();
    let mut sigma: Mat = (0..p).map(|a| (0..p).map(|c| if a == c { let v: Vec<f64> = rows.iter().filter_map(|r| r[a]).collect(); v.iter().map(|x| (x - mu[a]).powi(2)).sum::<f64>() / v.len() as f64 } else { 0.0 }).collect()).collect();
    for _ in 0..10000 {
        let mut t1 = vec![0.0; p];
        let mut t2 = vec![vec![0.0; p]; p];
        for r in rows {
            let o: Vec<usize> = (0..p).filter(|&j| r[j].is_some()).collect();
            let m: Vec<usize> = (0..p).filter(|&j| r[j].is_none()).collect();
            let mut x: Vec<f64> = r.iter().map(|v| v.unwrap_or(0.0)).collect();
            let mut extra = vec![vec![0.0; p]; p];
            if !m.is_empty() {
                let soo: Mat = o.iter().map(|&a| o.iter().map(|&c| sigma[a][c]).collect()).collect();
                let inv = if o.is_empty() { Vec::new() } else { invert_cov(&soo)? };
                // Regression of the missing on the observed: B = S_mo S_oo⁻¹.
                let bm: Mat = m.iter().map(|&a| (0..o.len()).map(|k| o.iter().enumerate().map(|(l, &c)| sigma[a][c] * inv[l][k]).sum()).collect()).collect();
                for (mi, &a) in m.iter().enumerate() {
                    x[a] = mu[a] + o.iter().enumerate().map(|(k, &c)| bm[mi][k] * (r[c].expect("observed") - mu[c])).sum::<f64>();
                }
                for (mi, &a) in m.iter().enumerate() {
                    for &c in &m {
                        extra[a][c] = sigma[a][c] - o.iter().enumerate().map(|(k, &oc)| bm[mi][k] * sigma[oc][c]).sum::<f64>();
                    }
                }
            }
            for a in 0..p {
                t1[a] += x[a];
                for c in 0..p {
                    t2[a][c] += x[a] * x[c] + extra[a][c];
                }
            }
        }
        let new_mu: Vec<f64> = t1.iter().map(|v| v / n).collect();
        let new_sigma: Mat = (0..p).map(|a| (0..p).map(|c| t2[a][c] / n - new_mu[a] * new_mu[c]).collect()).collect();
        // The change on each variable's own scale (relative to its standard deviation or variance), so a variable in
        // large units doesn't keep EM going on rounding alone.
        let sd: Vec<f64> = (0..p).map(|a| new_sigma[a][a].abs().sqrt().max(1e-300)).collect();
        let change = new_mu.iter().zip(&mu).enumerate().map(|(a, (x, y))| (x - y).abs() / sd[a]).chain((0..p).flat_map(|a| (0..p).map(move |c| (a, c))).map(|(a, c)| (new_sigma[a][c] - sigma[a][c]).abs() / (sd[a] * sd[c]))).fold(0.0, f64::max);
        mu = new_mu;
        sigma = new_sigma;
        if change < 1e-12 {
            break;
        }
    }
    Some((mu, sigma))
}

/// Maximum likelihood mean and covariance of multivariate normal data with missing values, by EM.
/// The inverse of a covariance matrix, found on its correlation scale: variables in very different units (dollars
/// beside a 0/1 code) would otherwise look singular to a tolerance set by the largest entry.
fn invert_cov(s: &Mat) -> Option<Mat> {
    let d: Vec<f64> = s.iter().enumerate().map(|(i, r)| r[i].sqrt()).collect();
    if d.iter().any(|v| !(v.is_finite() && *v > 0.0)) {
        return None;
    }
    let r: Mat = s.iter().enumerate().map(|(i, row)| row.iter().enumerate().map(|(j, v)| v / (d[i] * d[j])).collect()).collect();
    let inv = invert(&r)?;
    Some(inv.iter().enumerate().map(|(i, row)| row.iter().enumerate().map(|(j, v)| v / (d[i] * d[j])).collect()).collect())
}
