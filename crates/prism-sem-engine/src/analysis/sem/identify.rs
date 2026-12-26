//! Whether a model is identified, before it is estimated: the counting rule (no more free parameters than sample
//! moments) and the rank of the Jacobian of the implied moments (Wald's rank rule, checked numerically).
//!
//! The rank is taken at a few points near the starting values, moved off them by fixed amounts. A model can look rank
//! deficient at one unlucky point (a two-indicator factor when its covariances are all zero), so it counts as not
//! identified only when no point gives full rank. The parameters named are those that can move together without changing
//! any implied moment: the nonzero entries of the Jacobian's null vectors.

use serde::{Deserialize, Serialize};

use super::model::{Matrix, Model};
use crate::analysis::linalg::{symmetric_eigen, Mat};
use super::effects::uniform;
use prismqda_stats::rng::SplitMix64;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Identification {
    /// Sample moments the model can use (those of fixed predictors left out).
    pub moments: usize,
    pub free: usize,
    /// How many more parameters there are than the data can tell apart; 0 when the model is identified.
    pub excess: usize,
    /// The parameters that can't be told apart, by name.
    pub unidentified: Vec<String>,
}

impl Identification {
    pub fn is_identified(&self) -> bool {
        self.excess == 0
    }

    /// Why the model can't be estimated, in words for the user.
    pub fn message(&self) -> String {
        let few = if self.free > self.moments {
            format!("it has {} free parameters but the data supply only {} variances, covariances and means. ", self.free, self.moments)
        } else {
            String::new()
        };
        let shown = 12;
        let mut names = self.unidentified.iter().take(shown).cloned().collect::<Vec<_>>();
        if self.unidentified.len() > shown {
            names.push(format!("{} more", self.unidentified.len() - shown));
        }
        format!(
            "The model is not identified: {few}{} can't be given unique values. Fix or constrain at least {} of them (for example, fix one loading or the variance of each factor), or remove a path.",
            crate::apa::series(&names),
            if self.excess == 1 { "one".to_string() } else { self.excess.to_string() }
        )
    }
}

/// The implied moments the data can speak to, as one vector.
fn moments_at(model: &Model, th: &[f64]) -> Option<Vec<f64>> {
    let p = model.p();
    let x = |i: usize| model.xvars.contains(&i);
    let mut out = Vec::new();
    for g in 0..model.groups {
        let im = model.implied_full(g, th)?;
        for i in 0..p {
            for j in 0..=i {
                // The delta parameterization fixes an ordinal variable's variance at 1.
                if (x(i) && x(j)) || (i == j && model.ordinal.contains(&i)) {
                    continue;
                }
                out.push(im.full[i][j]);
            }
            if model.meanstructure && !x(i) {
                out.push(im.mean[i]);
            }
        }
    }
    Some(out)
}

pub fn check(model: &Model) -> Identification {
    // Thresholds each have a proportion of their own, so they are always identified.
    let mut threshold = vec![false; model.nfree];
    let mut size = vec![0.0f64; model.nfree];
    let var_of = |i: usize| model.params.iter().find(|q| q.mat == Matrix::S && q.i == i && q.j == i).map_or(1.0, |q| q.value.abs().max(1e-3));
    for q in &model.params {
        let Some(k) = q.free else { continue };
        threshold[k] = q.mat == Matrix::T;
        size[k] = match q.mat {
            Matrix::A => (var_of(q.i) / var_of(q.j)).sqrt(),
            Matrix::S if q.i == q.j => q.value.abs().max(1e-3),
            Matrix::S => (var_of(q.i) * var_of(q.j)).sqrt(),
            _ => var_of(q.i).sqrt(),
        };
    }
    let used: Vec<usize> = (0..model.nfree).filter(|&k| !threshold[k]).collect();
    let start = model.theta();
    let mut moments = moments_at(model, &start).map_or(0, |m| m.len());
    let q = used.len();
    let mut rng = SplitMix64::new(1);
    // The best rank found, with the null space there.
    let mut best: Option<(usize, Vec<usize>)> = None;
    for _ in 0..4 {
        let mut th = start.clone();
        for &k in &used {
            th[k] += size[k] * (0.05 + 0.25 * uniform(&mut rng)) * if uniform(&mut rng) < 0.3 { -1.0 } else { 1.0 };
        }
        let mut cols: Mat = Vec::with_capacity(q);
        for &k in &used {
            let h = 1e-5 * size[k].max(th[k].abs());
            let (mut up, mut dn) = (th.clone(), th.clone());
            up[k] += h;
            dn[k] -= h;
            let (Some(a), Some(b)) = (moments_at(model, &up), moments_at(model, &dn)) else { break };
            moments = a.len();
            cols.push(a.iter().zip(&b).map(|(x, y)| (x - y) / (2.0 * h)).collect());
        }
        if cols.len() < q {
            continue;
        }
        let norm: Vec<f64> = cols.iter().map(|c| c.iter().map(|v| v * v).sum::<f64>().sqrt()).collect();
        for (c, n) in cols.iter_mut().zip(&norm) {
            c.iter_mut().for_each(|v| *v /= n.max(1e-300));
        }
        let gram: Mat = (0..q).map(|a| (0..q).map(|b| cols[a].iter().zip(&cols[b]).map(|(x, y)| x * y).sum()).collect()).collect();
        let (vals, vecs) = symmetric_eigen(&gram);
        // Central differences are good to about ten digits, so a true zero shows as less than 1e-14 here.
        let null: Vec<usize> = (0..q).filter(|&e| vals[e] < 1e-12 * q as f64).collect();
        let rank = q - null.len();
        if best.as_ref().is_none_or(|b| rank > b.0) {
            let part = (0..q).filter(|&k| null.iter().map(|&e| vecs[k][e].powi(2)).sum::<f64>() > 1e-8).collect();
            best = Some((rank, part));
        }
        if rank == q {
            break;
        }
    }
    let Some((rank, part)) = best else {
        // The moments couldn't be computed near the start; estimation will say what is wrong.
        return Identification { moments, free: q, excess: 0, unidentified: Vec::new() };
    };
    let mut unidentified: Vec<String> = Vec::new();
    for k in part {
        let name = model.params.iter().find(|p| p.free == Some(used[k])).map(|p| if model.groups > 1 { format!("{} (group {})", p.name(), p.group + 1) } else { p.name() });
        unidentified.extend(name);
    }
    Identification { moments, free: q, excess: q - rank, unidentified }
}
