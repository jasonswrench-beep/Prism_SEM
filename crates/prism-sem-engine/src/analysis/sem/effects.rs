//! Direct, indirect and total effects among the variables a model's regressions connect, and Monte Carlo confidence
//! intervals.
//!
//! With the regressions in A, the total effects are (I − A)⁻¹ − I and the indirect ones what is left after taking A
//! away. A Monte Carlo interval draws parameter vectors from the normal distribution with the estimates as means and
//! their covariance matrix, and takes percentiles of the effect computed from each draw (MacKinnon, Lockwood & Williams,
//! 2004), so it need not be symmetric.

use super::model::{Matrix, Model};
use crate::analysis::linalg::{cholesky, invert, Mat};
use prismqda_stats::dist::norm_quantile;
use prismqda_stats::rng::SplitMix64;

/// One predictor and outcome with a directed path, of any length, between them.
#[derive(Debug, Clone, PartialEq)]
pub struct Pair {
    pub group: usize,
    pub from: usize,
    pub to: usize,
    pub direct: bool,
    pub indirect: bool,
}

/// The pairs, or none when the regressions form a loop (whose effects have no finite list of paths) or nothing is
/// mediated.
pub fn pairs(model: &Model) -> Vec<Pair> {
    let t = model.t();
    let mut out = Vec::new();
    for g in 0..model.groups {
        let mut edge = vec![vec![false; t]; t];
        for q in model.params.iter().filter(|q| q.group == g && q.op == "~" && q.mat == Matrix::A) {
            edge[q.i][q.j] = q.free.is_some() || q.value != 0.0;
        }
        // reach[k][to][from]: a path of exactly two or more steps.
        let step = |r: &Vec<Vec<bool>>| -> Vec<Vec<bool>> { (0..t).map(|i| (0..t).map(|j| (0..t).any(|k| edge[i][k] && r[k][j])).collect()).collect() };
        let mut longer = vec![vec![false; t]; t];
        let mut r = edge.clone();
        for _ in 1..t.max(2) {
            r = step(&r);
            for i in 0..t {
                for j in 0..t {
                    longer[i][j] |= r[i][j];
                }
            }
        }
        if (0..t).any(|i| longer[i][i]) {
            return Vec::new();
        }
        for to in 0..t {
            for from in 0..t {
                if edge[to][from] || longer[to][from] {
                    out.push(Pair { group: g, from, to, direct: edge[to][from], indirect: longer[to][from] });
                }
            }
        }
    }
    if out.iter().any(|p| p.indirect) { out } else { Vec::new() }
}

/// Direct, indirect and total effect of every pair in turn, in the data's units, then the same standardized.
pub fn values(model: &Model, pairs: &[Pair], th: &[f64]) -> Vec<f64> {
    let t = model.t();
    let (mut raw, mut std) = (Vec::new(), Vec::new());
    for g in 0..model.groups {
        let mut a = vec![vec![0.0; t]; t];
        for q in model.params.iter().filter(|q| q.group == g && q.op == "~" && q.mat == Matrix::A) {
            a[q.i][q.j] = q.free.map_or(q.value, |k| th[k]);
        }
        let ia: Mat = (0..t).map(|i| (0..t).map(|j| f64::from(u8::from(i == j)) - a[i][j]).collect()).collect();
        let b = invert(&ia);
        let sd: Vec<f64> = model.implied_full(g, th).map_or(vec![f64::NAN; t], |im| (0..t).map(|i| im.full[i][i].sqrt()).collect());
        for p in pairs.iter().filter(|p| p.group == g) {
            let total = b.as_ref().map_or(f64::NAN, |b| b[p.to][p.from]);
            let direct = a[p.to][p.from];
            let s = sd[p.from] / sd[p.to];
            for v in [direct, total - direct, total] {
                raw.push(v);
                std.push(v * s);
            }
        }
    }
    raw.extend(std);
    raw
}

/// A number from 0 up to 1.
pub(super) fn uniform(rng: &mut SplitMix64) -> f64 {
    (rng.next_u64() >> 11) as f64 / (1u64 << 53) as f64
}

/// `draws` parameter vectors from N(θ, V); None when V isn't positive definite.
pub fn draw(th: &[f64], v: &Mat, draws: usize, seed: u64) -> Option<Mat> {
    let l = cholesky(v)?;
    let mut rng = SplitMix64::new(seed);
    Some(
        (0..draws)
            .map(|_| {
                let z: Vec<f64> = (0..th.len()).map(|_| norm_quantile(uniform(&mut rng).clamp(1e-300, 1.0 - 1e-16))).collect();
                (0..th.len()).map(|i| th[i] + (0..=i).map(|j| l[i][j] * z[j]).sum::<f64>()).collect()
            })
            .collect(),
    )
}

/// The percentile interval of some draws (linear interpolation, R's quantile type 7).
pub fn percentile(mut x: Vec<f64>, level: f64) -> Option<(f64, f64)> {
    x.retain(|v| v.is_finite());
    if x.len() < 20 {
        return None;
    }
    x.sort_by(f64::total_cmp);
    let at = |p: f64| {
        let h = (x.len() - 1) as f64 * p;
        let k = h.floor() as usize;
        x[k] + (h - k as f64) * (x[(k + 1).min(x.len() - 1)] - x[k])
    };
    Some((at((1.0 - level) / 2.0), at((1.0 + level) / 2.0)))
}
