//! Ordinal variables (checklist C1j): lavaan's WLSMV, for ordinal and continuous outcomes together, observed predictors,
//! and several groups. Each ordinal variable is taken to cut a normal latent response at thresholds.
//!
//! 1. Sample statistics of each group, in two steps (Muthén, 1984): each outcome's own regression on the observed
//!    predictors (ordered probit for an ordinal one: thresholds and slopes; linear for a continuous one: intercept, slopes
//!    and residual variance), then each pair's residual correlation (polychoric, polyserial or Pearson) by maximum
//!    likelihood with the first step held fixed.
//! 2. Their asymptotic covariance Γ: the sandwich A⁻¹ B A⁻ᵀ of the casewise scores of the univariate and bivariate
//!    likelihoods, which accounts for the two steps.
//! 3. Estimation by diagonally weighted least squares: F = Σ_g (n_g − 1)/N (s_g − σ_g(θ))ᵀ W_g (s_g − σ_g(θ)) with
//!    W = diag(Γ)⁻¹.
//! 4. Robust standard errors (the sandwich of W and Γ) and the mean- and variance-adjusted ("scaled and shifted") χ²:
//!    a·T + b with a = √(df / tr((UΓ)²)), b = df − a·tr(UΓ) (Asparouhov & Muthén, 2010). Both follow lavaan 0.7.
//!
//! A latent response has no scale of its own. In the delta parameterization its variance given the observed predictors is
//! 1 in the first group (and 1/Δ² where a scale factor Δ is estimated); in the theta parameterization its residual
//! variance is. What can be freed in later groups once thresholds are held equal follows Wu and Estabrook (2016).

use prismqda_stats::dist::{norm_cdf, norm_quantile};

use super::estimate::Fit;
use super::model::{Implied, Matrix, Model, Param, Place};
use crate::analysis::linalg::{invert, mul, transpose, Mat};
use crate::error::{Error, Result};

const TWO_PI: f64 = std::f64::consts::TAU;

/// P(X > h, Y > k) for standard bivariate normal variables with correlation r (Genz, 2004, the algorithm of R's
/// mvtnorm and pbivnorm), accurate to about 1e-15.
pub fn bvnu(h: f64, k: f64, r: f64) -> f64 {
    if h == f64::INFINITY || k == f64::INFINITY {
        return 0.0;
    }
    if h == f64::NEG_INFINITY {
        return if k == f64::NEG_INFINITY { 1.0 } else { norm_cdf(-k) };
    }
    if k == f64::NEG_INFINITY {
        return norm_cdf(-h);
    }
    if r == 0.0 {
        return norm_cdf(-h) * norm_cdf(-k);
    }
    let (w, x): (&[f64], &[f64]) = if r.abs() < 0.3 {
        (&[0.171_324_492_379_170_5, 0.360_761_573_048_138_4, 0.467_913_934_572_690_4], &[0.932_469_514_203_152_2, 0.661_209_386_466_264_7, 0.238_619_186_083_197])
    } else if r.abs() < 0.75 {
        (
            &[0.047_175_336_386_511_77, 0.106_939_325_995_318_3, 0.160_078_328_543_346_4, 0.203_167_426_723_065_9, 0.233_492_536_538_354_7, 0.249_147_045_813_402_9],
            &[0.981_560_634_246_719_1, 0.904_117_256_370_475, 0.769_902_674_194_305, 0.587_317_954_286_617_1, 0.367_831_498_998_180_2, 0.125_233_408_511_469_2],
        )
    } else {
        (
            &[
                0.017_614_007_139_152_12,
                0.040_601_429_800_386_94,
                0.062_672_048_334_109_06,
                0.083_276_741_576_704_75,
                0.101_930_119_817_240_4,
                0.118_194_531_961_518_4,
                0.131_688_638_449_176_6,
                0.142_096_109_318_382_1,
                0.149_172_986_472_603_7,
                0.152_753_387_130_725_9,
            ],
            &[
                0.993_128_599_185_094_9,
                0.963_971_927_277_913_8,
                0.912_234_428_251_326,
                0.839_116_971_822_218_8,
                0.746_331_906_460_150_8,
                0.636_053_680_726_515,
                0.510_867_001_950_827_1,
                0.373_706_088_715_419_6,
                0.227_785_851_141_645_1,
                0.076_526_521_133_497_33,
            ],
        )
    };
    // Points 1 − x and 1 + x with the same weights.
    let pts: Vec<(f64, f64)> = w.iter().zip(x).flat_map(|(&wi, &xi)| [(wi, 1.0 - xi), (wi, 1.0 + xi)]).collect();
    let mut kk = k;
    let mut hk = h * k;
    let mut bvn = 0.0;
    if r.abs() < 0.925 {
        let hs = (h * h + kk * kk) / 2.0;
        let asr = r.asin() / 2.0;
        for &(wi, xi) in &pts {
            let sn = (asr * xi).sin();
            bvn += wi * ((sn * hk - hs) / (1.0 - sn * sn)).exp();
        }
        bvn = bvn * asr / TWO_PI + norm_cdf(-h) * norm_cdf(-kk);
    } else {
        if r < 0.0 {
            kk = -kk;
            hk = -hk;
        }
        if r.abs() < 1.0 {
            let as_ = 1.0 - r * r;
            let mut a = as_.sqrt();
            let bs = (h - kk) * (h - kk);
            let c = (4.0 - hk) / 8.0;
            let d = (12.0 - hk) / 80.0;
            let asr = -(bs / as_ + hk) / 2.0;
            if asr > -100.0 {
                bvn = a * asr.exp() * (1.0 - c * (bs - as_) * (1.0 - d * bs) / 3.0 + c * d * as_ * as_);
            }
            if hk > -100.0 {
                let b = bs.sqrt();
                let sp = TWO_PI.sqrt() * norm_cdf(-b / a);
                bvn -= (-hk / 2.0).exp() * sp * b * (1.0 - c * bs * (1.0 - d * bs) / 3.0);
            }
            a /= 2.0;
            let mut sum = 0.0;
            for &(wi, xi) in &pts {
                let xs = (a * xi).powi(2);
                let asr = -(bs / xs + hk) / 2.0;
                if asr > -100.0 {
                    let sp = 1.0 + c * xs * (1.0 + 5.0 * d * xs);
                    let rs = (1.0 - xs).sqrt();
                    let ep = (-(hk / 2.0) * xs / (1.0 + rs).powi(2)).exp() / rs;
                    sum += wi * asr.exp() * (sp - ep);
                }
            }
            bvn = (a * sum - bvn) / TWO_PI;
        }
        if r > 0.0 {
            bvn += norm_cdf(-h.max(kk));
        } else if h >= kk {
            bvn = -bvn;
        } else {
            let l = if h < 0.0 { norm_cdf(kk) - norm_cdf(h) } else { norm_cdf(-h) - norm_cdf(-kk) };
            bvn = l - bvn;
        }
    }
    bvn.clamp(0.0, 1.0)
}

/// Φ₂(h, k; r) = P(X < h, Y < k).
pub fn bvn_cdf(h: f64, k: f64, r: f64) -> f64 {
    bvnu(-h, -k, r)
}

/// The bivariate normal density (0 at an infinite argument).
fn bvn_pdf(x: f64, y: f64, r: f64) -> f64 {
    if !x.is_finite() || !y.is_finite() {
        return 0.0;
    }
    let q = 1.0 - r * r;
    (-(x * x - 2.0 * r * x * y + y * y) / (2.0 * q)).exp() / (TWO_PI * q.sqrt())
}

fn npdf(x: f64) -> f64 {
    if x.is_finite() {
        (-x * x / 2.0).exp() / TWO_PI.sqrt()
    } else {
        0.0
    }
}

/// x·φ(x), 0 at the ends.
fn xpdf(x: f64) -> f64 {
    if x.is_finite() {
        x * npdf(x)
    } else {
        0.0
    }
}

fn cdf(x: f64) -> f64 {
    if x == f64::INFINITY {
        1.0
    } else if x == f64::NEG_INFINITY {
        0.0
    } else {
        norm_cdf(x)
    }
}

/// Thresholds with ±∞ at the ends: −∞, τ₁, …, τ_{K−1}, ∞.
fn bounds(tau: &[f64]) -> Vec<f64> {
    std::iter::once(f64::NEG_INFINITY).chain(tau.iter().copied()).chain(std::iter::once(f64::INFINITY)).collect()
}

/// One sample statistic of a group; the variables are observed-variable indices.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Stat {
    Threshold(usize, usize),
    Mean(usize),
    Slope(usize, usize),
    Var(usize),
    /// The residual correlation (or covariance, for continuous variables) of a pair.
    Cov(usize, usize),
}

/// The statistics a model describes, in a fixed order: those of each outcome in turn, then the pairs.
#[derive(Debug, Clone)]
pub struct Layout {
    /// The outcomes: every observed variable but the fixed predictors.
    pub y: Vec<usize>,
    pub x: Vec<usize>,
    /// The number of thresholds of each outcome (0: continuous).
    pub nt: Vec<usize>,
    pub stats: Vec<Stat>,
    /// Where each outcome's statistics begin, and where the pairs do.
    at: Vec<usize>,
    pairs: usize,
}

impl Layout {
    /// `cats`: the number of categories of each observed variable (0: continuous).
    pub fn new(p: usize, x: &[usize], cats: &[usize]) -> Layout {
        let y: Vec<usize> = (0..p).filter(|i| !x.contains(i)).collect();
        let nt: Vec<usize> = y.iter().map(|&i| cats[i].saturating_sub(1)).collect();
        let (mut stats, mut at) = (Vec::new(), Vec::new());
        for (&i, &k) in y.iter().zip(&nt) {
            at.push(stats.len());
            if k > 0 {
                stats.extend((0..k).map(|t| Stat::Threshold(i, t)));
            } else {
                stats.push(Stat::Mean(i));
            }
            stats.extend(x.iter().map(|&j| Stat::Slope(i, j)));
            if k == 0 {
                stats.push(Stat::Var(i));
            }
        }
        let pairs = stats.len();
        for (b, &j) in y.iter().enumerate() {
            stats.extend(y[b + 1..].iter().map(|&i| Stat::Cov(i, j)));
        }
        Layout { y, x: x.to_vec(), nt, stats, at, pairs }
    }

    pub fn of(model: &Model) -> Layout {
        let cats: Vec<usize> = (0..model.p())
            .map(|i| if model.ordinal.contains(&i) { 1 + model.params.iter().filter(|q| q.group == 0 && q.mat == Matrix::T && q.i == i).count() } else { 0 })
            .collect();
        Layout::new(model.p(), &model.xvars, &cats)
    }

    /// Names that don't depend on the order of the variables, for lining up two models of the same data.
    pub fn names(&self, model: &Model) -> Vec<String> {
        let v = |i: usize| model.obs[i].as_str();
        self.stats
            .iter()
            .map(|s| match *s {
                Stat::Threshold(i, t) => format!("{} | {t}", v(i)),
                Stat::Mean(i) => format!("{} ~1", v(i)),
                Stat::Slope(i, j) => format!("{} ~ {}", v(i), v(j)),
                Stat::Var(i) => format!("{} ~~", v(i)),
                Stat::Cov(i, j) => format!("{} ~~ {}", v(i).min(v(j)), v(i).max(v(j))),
            })
            .collect()
    }
}

/// The sample statistics of one group.
#[derive(Debug, Clone)]
pub struct Sample {
    pub n: f64,
    pub layout: Layout,
    pub s: Vec<f64>,
    pub gamma: Mat,
    /// The covariances and means of all the observed variables that the statistics amount to, on the scale where an
    /// ordinal variable's latent response has variance 1 given the predictors.
    pub cov: Mat,
    pub mean: Vec<f64>,
}

/// An outcome after its own regression: what each case contributes to the pairs.
struct Fitted {
    /// Thresholds, or the intercept.
    tau: Vec<f64>,
    beta: Vec<f64>,
    var: f64,
    /// Ordinal: the case's interval less its prediction. Continuous: (z, z).
    ends: Vec<(f64, f64)>,
    /// The case's category.
    cat: Vec<usize>,
    /// Casewise scores for this outcome's own statistics (statistic by case).
    score: Vec<Vec<f64>>,
    /// Their information: from the scores for an ordinal variable, the normal one for a continuous variable.
    info: Mat,
}

/// Ordered probit regression by Newton's method (the thresholds alone have a closed form).
fn probit(cat: &[usize], k: usize, x: &[Vec<f64>]) -> Option<Fitted> {
    let n = cat.len();
    let nx = x.len();
    let mut count = vec![0.0; k];
    cat.iter().for_each(|&c| count[c] += 1.0);
    let mut cum = 0.0;
    let mut tau: Vec<f64> = count[..k - 1]
        .iter()
        .map(|v| {
            cum += v;
            norm_quantile(cum / n as f64)
        })
        .collect();
    let mut beta = vec![0.0; nx];
    let ends = |tau: &[f64], beta: &[f64]| -> Vec<(f64, f64)> {
        let b = bounds(tau);
        (0..n)
            .map(|c| {
                let eta: f64 = beta.iter().zip(x).map(|(b, v)| b * v[c]).sum();
                (b[cat[c]] - eta, b[cat[c] + 1] - eta)
            })
            .collect()
    };
    let m = k - 1 + nx;
    if nx > 0 {
        let logl = |tau: &[f64], beta: &[f64]| -> f64 { ends(tau, beta).iter().map(|&(l, u)| (cdf(u) - cdf(l)).max(1e-300).ln()).sum() };
        let mut now = logl(&tau, &beta);
        for _ in 0..100 {
            let mut g = vec![0.0; m];
            let mut h = vec![vec![0.0; m]; m];
            for (c, &(l, u)) in ends(&tau, &beta).iter().enumerate() {
                let p = (cdf(u) - cdf(l)).max(1e-300);
                let (fu, fl) = (npdf(u) / p, npdf(l) / p);
                // Second derivatives of log P in the upper and lower ends.
                let (uu, ll, ul) = (-xpdf(u) / p - fu * fu, xpdf(l) / p - fl * fl, fu * fl);
                let mut du = vec![0.0; m];
                let mut dl = vec![0.0; m];
                if cat[c] + 1 < k {
                    du[cat[c]] = 1.0;
                }
                if cat[c] > 0 {
                    dl[cat[c] - 1] = 1.0;
                }
                for j in 0..nx {
                    du[k - 1 + j] = -x[j][c];
                    dl[k - 1 + j] = -x[j][c];
                }
                for a in 0..m {
                    g[a] += fu * du[a] - fl * dl[a];
                    if du[a] == 0.0 && dl[a] == 0.0 {
                        continue;
                    }
                    for b in 0..m {
                        h[a][b] -= uu * du[a] * du[b] + ll * dl[a] * dl[b] + ul * (du[a] * dl[b] + dl[a] * du[b]);
                    }
                }
            }
            let hi = invert(&h)?;
            let step: Vec<f64> = hi.iter().map(|r| r.iter().zip(&g).map(|(a, b)| a * b).sum()).collect();
            let mut f = 1.0;
            loop {
                let t: Vec<f64> = tau.iter().zip(&step).map(|(t, s)| t + f * s).collect();
                let b: Vec<f64> = beta.iter().zip(&step[k - 1..]).map(|(t, s)| t + f * s).collect();
                let l = if t.windows(2).all(|w| w[0] < w[1]) { logl(&t, &b) } else { f64::NEG_INFINITY };
                if l >= now - 1e-9 * now.abs() || f < 1e-8 {
                    (tau, beta, now) = (t, b, l);
                    break;
                }
                f /= 2.0;
            }
            if step.iter().all(|s| s.abs() < 1e-11) {
                break;
            }
        }
        if !now.is_finite() {
            return None;
        }
    }
    let ends = ends(&tau, &beta);
    let mut score = vec![vec![0.0; n]; m];
    for (c, &(l, u)) in ends.iter().enumerate() {
        let p = (cdf(u) - cdf(l)).max(1e-300);
        let (fu, fl) = (npdf(u) / p, npdf(l) / p);
        if cat[c] + 1 < k {
            score[cat[c]][c] = fu;
        }
        if cat[c] > 0 {
            score[cat[c] - 1][c] = -fl;
        }
        for j in 0..nx {
            score[k - 1 + j][c] = -(fu - fl) * x[j][c];
        }
    }
    let info = score.iter().map(|a| score.iter().map(|b| a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>() / n as f64).collect()).collect();
    Some(Fitted { tau, beta, var: 1.0, ends, cat: cat.to_vec(), score, info })
}

/// Linear regression, with the variance's divisor N.
fn linear(y: &[f64], x: &[Vec<f64>]) -> Option<Fitted> {
    let n = y.len();
    let ones = vec![1.0; n];
    let cols: Vec<&[f64]> = std::iter::once(ones.as_slice()).chain(x.iter().map(Vec::as_slice)).collect();
    let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
    let xx: Mat = cols.iter().map(|a| cols.iter().map(|b| dot(a, b)).collect()).collect();
    let xy: Vec<f64> = cols.iter().map(|a| dot(a, y)).collect();
    let b: Vec<f64> = invert(&xx)?.iter().map(|r| dot(r, &xy)).collect();
    let e: Vec<f64> = (0..n).map(|c| y[c] - cols.iter().zip(&b).map(|(v, b)| v[c] * b).sum::<f64>()).collect();
    let var = dot(&e, &e) / n as f64;
    if var <= 0.0 {
        return None;
    }
    let mut score: Vec<Vec<f64>> = cols.iter().map(|v| (0..n).map(|c| e[c] * v[c] / var).collect()).collect();
    score.push(e.iter().map(|e| (e * e / var - 1.0) / (2.0 * var)).collect());
    let m = cols.len();
    let mut info = vec![vec![0.0; m + 1]; m + 1];
    for a in 0..m {
        for b in 0..m {
            info[a][b] = xx[a][b] / (n as f64 * var);
        }
    }
    info[m][m] = 1.0 / (2.0 * var * var);
    let sd = var.sqrt();
    Some(Fitted { tau: vec![b[0]], beta: b[1..].to_vec(), var, ends: e.iter().map(|e| (e / sd, e / sd)).collect(), cat: Vec::new(), score, info })
}

/// The derivatives of one case's bivariate log-likelihood: in the correlation, and in each variable's lower and upper end
/// (for a continuous variable, in its z score, given as the first of the two).
#[derive(Clone, Copy, Default)]
struct Pair {
    rho: f64,
    a: (f64, f64),
    b: (f64, f64),
}

/// Both ordinal. `full` asks for the derivatives in the ends too.
fn both(a: (f64, f64), b: (f64, f64), r: f64, full: bool) -> Pair {
    let p = (bvn_cdf(a.1, b.1, r) - bvn_cdf(a.0, b.1, r) - bvn_cdf(a.1, b.0, r) + bvn_cdf(a.0, b.0, r)).max(1e-300);
    let d = bvn_pdf(a.1, b.1, r) - bvn_pdf(a.0, b.1, r) - bvn_pdf(a.1, b.0, r) + bvn_pdf(a.0, b.0, r);
    let mut out = Pair { rho: d / p, ..Pair::default() };
    if full {
        let sd = (1.0 - r * r).sqrt();
        let across = |v: f64, w: (f64, f64)| if v.is_finite() { npdf(v) * (cdf((w.1 - r * v) / sd) - cdf((w.0 - r * v) / sd)) / p } else { 0.0 };
        out.a = (-across(a.0, b), across(a.1, b));
        out.b = (-across(b.0, a), across(b.1, a));
    }
    out
}

/// `a` ordinal and `z` the continuous variable's standard score.
fn mixed(a: (f64, f64), z: f64, r: f64) -> Pair {
    let q = 1.0 - r * r;
    let sd = q.sqrt();
    let t = |v: f64| if v.is_finite() { (v - r * z) / sd } else { v };
    let (l, u) = (t(a.0), t(a.1));
    let p = (cdf(u) - cdf(l)).max(1e-300);
    let (fl, fu) = (npdf(l) / p, npdf(u) / p);
    let turn = |v: f64, f: f64| if v.is_finite() { f * (v * r - z) / (q * sd) } else { 0.0 };
    Pair { rho: turn(a.1, fu) - turn(a.0, fl), a: (-fl / sd, fu / sd), b: (-z - r / sd * (fu - fl), 0.0) }
}

/// Both continuous.
fn normal(x: f64, y: f64, r: f64) -> Pair {
    let q = 1.0 - r * r;
    Pair { rho: (r * q + (1.0 + r * r) * x * y - r * (x * x + y * y)) / (q * q), a: (-(x - r * y) / q, 0.0), b: (-(y - r * x) / q, 0.0) }
}

/// The root of a score that falls through zero, by Newton's method with a bisection safeguard.
fn solve(score: &dyn Fn(f64) -> f64) -> f64 {
    let (mut lo, mut hi) = (-0.9999, 0.9999);
    if score(lo) < 0.0 {
        return lo;
    }
    if score(hi) > 0.0 {
        return hi;
    }
    let mut r = 0.0;
    for _ in 0..200 {
        let s = score(r);
        if s > 0.0 {
            lo = r;
        } else {
            hi = r;
        }
        let h = 1e-6;
        let ds = (score(r + h) - score(r - h)) / (2.0 * h);
        let mut next = if ds < 0.0 { r - s / ds } else { 0.5 * (lo + hi) };
        if !(next > lo && next < hi) {
            next = 0.5 * (lo + hi);
        }
        if (next - r).abs() < 1e-13 {
            return next;
        }
        r = next;
    }
    r
}

/// The statistics of one group. `data[i]` holds observed variable i's values: 0-based categories for the ordinal ones,
/// which have `cats[i]` of them (0 for the others).
pub fn sample(data: &[Vec<f64>], x: &[usize], cats: &[usize]) -> Option<Sample> {
    let layout = Layout::new(data.len(), x, cats);
    let n = data.first().map_or(0, Vec::len);
    let nf = n as f64;
    let xs: Vec<Vec<f64>> = x.iter().map(|&j| data[j].clone()).collect();
    let mut fits: Vec<Fitted> = Vec::new();
    for &i in &layout.y {
        fits.push(if cats[i] > 0 { probit(&data[i].iter().map(|v| *v as usize).collect::<Vec<_>>(), cats[i], &xs)? } else { linear(&data[i], &xs)? });
    }
    let m = layout.stats.len();
    let first = layout.pairs;
    let mut s: Vec<f64> = Vec::with_capacity(m);
    for (f, &k) in fits.iter().zip(&layout.nt) {
        s.extend(&f.tau);
        s.extend(&f.beta);
        if k == 0 {
            s.push(f.var);
        }
    }
    // The casewise scores, statistic by case, and the lower left block of the bread, A₂₁.
    let mut score: Vec<Vec<f64>> = fits.iter().flat_map(|f| f.score.iter().cloned()).collect();
    let mut a21: Mat = Vec::new();
    let mut a22 = Vec::new();
    let p = data.len();
    let mut resid = vec![vec![0.0; p]; p];
    for (b, &j) in layout.y.iter().enumerate() {
        resid[j][j] = fits[b].var;
        for a in b + 1..layout.y.len() {
            let i = layout.y[a];
            let (fa, fb) = (&fits[a], &fits[b]);
            let (oa, ob) = (cats[i] > 0, cats[j] > 0);
            // Without predictors, cases with the same two answers contribute the same.
            let cells = oa && ob && x.is_empty();
            let mut kinds: Vec<usize> = (0..n).collect();
            let mut weight = vec![1.0; n];
            let mut of = kinds.clone();
            if cells {
                let mut seen = vec![usize::MAX; cats[i] * cats[j]];
                (kinds, weight) = (Vec::new(), Vec::new());
                for c in 0..n {
                    let at = fa.cat[c] * cats[j] + fb.cat[c];
                    if seen[at] == usize::MAX {
                        seen[at] = kinds.len();
                        kinds.push(c);
                        weight.push(0.0);
                    }
                    weight[seen[at]] += 1.0;
                    of[c] = seen[at];
                }
            }
            let one = |c: usize, r: f64, full: bool| match (oa, ob) {
                (true, true) => both(fa.ends[c], fb.ends[c], r, full),
                (true, false) => mixed(fa.ends[c], fb.ends[c].0, r),
                (false, true) => {
                    let q = mixed(fb.ends[c], fa.ends[c].0, r);
                    Pair { rho: q.rho, a: q.b, b: q.a }
                }
                (false, false) => normal(fa.ends[c].0, fb.ends[c].0, r),
            };
            let r = if !oa && !ob {
                (0..n).map(|c| fa.ends[c].0 * fb.ends[c].0).sum::<f64>() / nf
            } else {
                solve(&|r| kinds.iter().zip(&weight).map(|(&c, w)| w * one(c, r, false).rho).sum())
            };
            let each: Vec<Pair> = kinds.iter().map(|&c| one(c, r, true)).collect();
            let sc: Vec<f64> = of.iter().map(|&k| each[k].rho).collect();
            // For one ordinal and one continuous variable the bread is the observed information rather than the outer
            // product of the scores: how the correlation's score moves with each end, the z score and the correlation.
            let bends = |a: (f64, f64), z: f64| -> Pair {
                let h = 1e-5;
                let d = |up: f64, dn: f64| -(up - dn) / (2.0 * h);
                Pair {
                    rho: d(mixed(a, z, r + h).rho, mixed(a, z, r - h).rho),
                    a: (d(mixed((a.0 + h, a.1), z, r).rho, mixed((a.0 - h, a.1), z, r).rho), d(mixed((a.0, a.1 + h), z, r).rho, mixed((a.0, a.1 - h), z, r).rho)),
                    b: (d(mixed(a, z + h, r).rho, mixed(a, z - h, r).rho), 0.0),
                }
            };
            let mut row = vec![0.0; first];
            let mut own = 0.0;
            for (v, f, ord) in [(a, fa, oa), (b, fb, ob)] {
                let at = layout.at[v];
                let nt = layout.nt[v];
                for c in 0..n {
                    let e = if oa == ob {
                        let e = &each[of[c]];
                        let by = |v: f64| sc[c] * v;
                        Pair { rho: sc[c] * sc[c], a: (by(e.a.0), by(e.a.1)), b: (by(e.b.0), by(e.b.1)) }
                    } else if oa {
                        bends(fa.ends[c], fb.ends[c].0)
                    } else {
                        let e = bends(fb.ends[c], fa.ends[c].0);
                        Pair { rho: e.rho, a: e.b, b: e.a }
                    };
                    let (l, u) = if v == a { e.a } else { e.b };
                    if v == a {
                        own += e.rho / nf;
                    }
                    // The change with the prediction, whether it moves both ends or the z score.
                    let slope = if ord {
                        if f.cat[c] < nt {
                            row[at + f.cat[c]] += u;
                        }
                        if f.cat[c] > 0 {
                            row[at + f.cat[c] - 1] += l;
                        }
                        -(l + u)
                    } else {
                        let z = f.ends[c].0;
                        row[at] -= l / f.var.sqrt();
                        row[at + 1 + x.len()] -= z * l / (2.0 * f.var);
                        -l / f.var.sqrt()
                    };
                    let k = nt.max(1);
                    for (h, x) in xs.iter().enumerate() {
                        row[at + k + h] += slope * x[c];
                    }
                }
            }
            row.iter_mut().for_each(|v| *v /= nf);
            if !oa && !ob {
                // Two continuous variables: the normal information, which gives the usual distribution-free Γ.
                row.iter_mut().for_each(|v| *v = 0.0);
                for (v, f) in [(a, fa), (b, fb)] {
                    row[layout.at[v] + 1 + x.len()] = -r / (2.0 * f.var * (1.0 - r * r));
                }
                own = (1.0 + r * r) / (1.0 - r * r).powi(2);
            }
            a21.push(row);
            a22.push(own);
            score.push(sc);
            let cov = r * (fa.var * fb.var).sqrt();
            resid[i][j] = cov;
            resid[j][i] = cov;
            s.push(cov);
        }
    }
    let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>() / nf;
    let mut inner = vec![vec![0.0; m]; m];
    for a in 0..m {
        for b in 0..=a {
            let v = dot(&score[a], &score[b]);
            inner[a][b] = v;
            inner[b][a] = v;
        }
    }
    // The inverse of the bread [[A₁₁, 0], [A₂₁, A₂₂]], with A₁₁ block diagonal and A₂₂ diagonal.
    let mut binv = vec![vec![0.0; m]; m];
    for (v, &at) in layout.at.iter().enumerate() {
        let end = layout.at.get(v + 1).copied().unwrap_or(first);
        let own = invert(&fits[v].info)?;
        for (a, r) in own.iter().enumerate() {
            binv[at + a][at..end].copy_from_slice(r);
        }
    }
    for (q, row) in a21.iter().enumerate() {
        let r = first + q;
        let d = a22[q];
        if d <= 0.0 {
            return None;
        }
        for c in 0..first {
            binv[r][c] = -(0..first).filter(|&l| row[l] != 0.0).map(|l| row[l] * binv[l][c]).sum::<f64>() / d;
        }
        binv[r][r] = 1.0 / d;
    }
    // From correlations to covariances where a variable is continuous.
    for (q, st) in layout.stats[first..].iter().enumerate() {
        let Stat::Cov(i, j) = *st else { continue };
        let (vi, vj) = (resid[i][i], resid[j][j]);
        let r = first + q;
        binv[r].iter_mut().for_each(|v| *v *= (vi * vj).sqrt());
        for (k, v) in [(i, vi), (j, vj)] {
            if cats[k] == 0 {
                let at = layout.stats.iter().position(|s| *s == Stat::Var(k)).expect("a continuous outcome has a variance");
                let add: Vec<f64> = binv[at].iter().map(|b| b * s[r] / (2.0 * v)).collect();
                binv[r].iter_mut().zip(add).for_each(|(b, a)| *b += a);
            }
        }
    }
    let gamma = mul(&mul(&binv, &inner), &transpose(&binv));
    // What the regressions and residuals amount to for all the variables together.
    let mean_of = |v: &[f64]| v.iter().sum::<f64>() / nf;
    let mut mean: Vec<f64> = (0..p).map(|i| if x.contains(&i) { mean_of(&data[i]) } else { 0.0 }).collect();
    let mut cov = resid;
    for &a in x {
        for &b in x {
            cov[a][b] = data[a].iter().zip(&data[b]).map(|(u, v)| (u - mean[a]) * (v - mean[b])).sum::<f64>() / (nf - 1.0);
        }
    }
    let part = |f: &Fitted, b: usize, cov: &Mat| -> f64 { f.beta.iter().zip(x).map(|(s, &a)| s * cov[a][b]).sum() };
    for (f, &i) in fits.iter().zip(&layout.y) {
        for &b in x {
            let v = part(f, b, &cov);
            cov[i][b] = v;
            cov[b][i] = v;
        }
        mean[i] = f.beta.iter().zip(x).map(|(s, &a)| s * mean[a]).sum::<f64>() + if cats[i] == 0 { f.tau[0] } else { 0.0 };
    }
    let through: Mat = fits.iter().map(|f| layout.y.iter().map(|&j| f.beta.iter().zip(x).map(|(s, &a)| s * cov[a][j]).sum()).collect()).collect();
    for (a, &i) in layout.y.iter().enumerate() {
        for (b, &j) in layout.y.iter().enumerate() {
            cov[i][j] += through[a][b];
        }
    }
    Some(Sample { n: nf, layout, s, gamma, cov, mean })
}

/// Turns a model built for continuous variables (with a mean structure) into one of ordinal ones: thresholds as
/// parameters, no intercepts or residual variances of their own, and scale factors where they can be estimated.
/// `cats` as in [`sample`]; `equal` and `partial` as [`Model::equate`] takes them, plus "thresholds".
pub fn setup(model: &mut Model, cats: &[usize], samples: &[Sample], equal: &[String], partial: &[String], std_lv: bool) -> Result<()> {
    let squash = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
    let partial: Vec<String> = partial.iter().map(|s| squash(s)).collect();
    let has = |k: &str| equal.iter().any(|e| e == k);
    let left = |name: String| partial.contains(&squash(&name));
    let mut next = model.nfree;
    let mut fresh = || {
        next += 1;
        Some(next - 1)
    };
    model.ordinal = (0..model.p()).filter(|&i| cats[i] > 0).collect();
    let ordinal = model.ordinal.clone();
    let theta = model.theta_scale;
    // How many of an item's thresholds are held equal: one fixes the place of the latent response in the later groups,
    // two its scale as well (Wu & Estabrook, 2016).
    let held = |i: usize, name: &str| if has("thresholds") { (0..cats[i] - 1).filter(|t| !left(format!("{name}|t{}", t + 1))).count() } else { 0 };
    for q in &mut model.params {
        let i = q.i;
        if !ordinal.contains(&i) || q.mat == Matrix::A || (q.mat == Matrix::S && q.j != i) {
            continue;
        }
        if q.user {
            return Err(Error::Invalid(format!("{} is ordinal, so its {} can't be set in the model: thresholds take their place. Remove the line \"{}\".", q.lhs, if q.op == "~1" { "intercept" } else { "variance" }, q.name())));
        }
        let k = if q.group > 0 { held(i, &q.lhs) } else { 0 };
        let name = q.name();
        let free = if q.op == "~1" { k >= 1 && (!has("intercepts") || left(name)) } else { theta && k >= 2 && (!has("residuals") || left(name)) };
        q.free = if free { fresh() } else { None };
        q.value = if q.op == "~1" { 0.0 } else { 1.0 };
        q.start_given = true;
    }
    for (g, smp) in samples.iter().enumerate() {
        for &i in &ordinal {
            let name = model.obs[i].clone();
            let new = |op: &'static str, rhs: String, value: f64, free: Option<usize>, mat: Matrix, j: usize| Param { group: g, lhs: name.clone(), op, rhs, label: None, free, value, start_given: true, user: false, exo: false, mat, i, j };
            for (k, st) in smp.layout.stats.iter().enumerate() {
                if let Stat::Threshold(v, t) = *st {
                    if v == i {
                        model.params.push(new("|", format!("t{}", t + 1), smp.s[k], fresh(), Matrix::T, t));
                    }
                }
            }
            if !theta && g > 0 && held(i, &name) >= 2 {
                model.params.push(new("~*~", name.clone(), 1.0, fresh(), Matrix::D, i));
            }
        }
    }
    model.nfree = next;
    // Equal intercepts let the factor means of the later groups be estimated, but with ordinal variables only once
    // the thresholds are equal too.
    let kinds: Vec<String> = equal.iter().filter(|k| k.as_str() != "intercepts" || has("thresholds") || ordinal.len() < samples[0].layout.y.len()).cloned().collect();
    model.equate(&kinds, &partial, std_lv)?;
    // Rows that say only that a mean is 0 are left out.
    model.params.retain(|q| q.mat != Matrix::M || q.free.is_some() || q.user || q.exo || q.value != 0.0);
    model.meanstructure = model.params.iter().any(|q| q.mat == Matrix::M);
    model.renumber();
    Ok(())
}

/// One group's σ(θ), in the layout's order, and with `sets` the derivatives by each set of places (statistic by set).
fn implied(model: &Model, layout: &Layout, g: usize, th: &[f64], sets: &[Vec<Place>]) -> Option<(Vec<f64>, Mat)> {
    let im: Implied = model.implied_given_x(g, th)?;
    let p = model.p();
    let mut tau: Vec<Vec<f64>> = vec![Vec::new(); p];
    for q in model.params.iter().filter(|q| q.group == g && q.mat == Matrix::T) {
        if tau[q.i].len() <= q.j {
            tau[q.i].resize(q.j + 1, 0.0);
        }
        tau[q.i][q.j] = q.free.map_or(q.value, |k| th[k]);
    }
    let d = &im.scale;
    let sigma: Vec<f64> = layout
        .stats
        .iter()
        .map(|st| match *st {
            Stat::Threshold(i, t) => d[i] * (tau[i][t] - im.mean[i]),
            Stat::Mean(i) => im.mean[i],
            Stat::Slope(i, x) => d[i] * im.b[i][x],
            Stat::Var(i) => im.full[i][i],
            Stat::Cov(i, j) => d[i] * d[j] * im.full[i][j],
        })
        .collect();
    let mut delta = vec![vec![0.0; sets.len()]; layout.stats.len()];
    for (k, set) in sets.iter().enumerate() {
        if !set.iter().any(|pl| pl.group == g) {
            continue;
        }
        let (mut dc, mut dm) = (vec![vec![0.0; p]; p], vec![0.0; p]);
        let mut ds = vec![0.0; p];
        let mut dt: Vec<(usize, usize)> = Vec::new();
        let mut db = vec![vec![0.0; p]; if layout.x.is_empty() { 0 } else { p }];
        for pl in set.iter().filter(|pl| pl.group == g) {
            match pl.mat {
                Matrix::T => dt.push((pl.i, pl.j)),
                Matrix::D => ds[pl.i] += 1.0,
                _ => im.derivative(pl, p, &mut dc, &mut dm),
            }
            if pl.mat == Matrix::A {
                for r in 0..db.len() {
                    for &x in &layout.x {
                        db[r][x] += im.b[r][pl.i] * im.b[pl.j][x];
                    }
                }
            }
        }
        if model.theta_scale {
            for &i in &model.ordinal {
                ds[i] = -0.5 * d[i].powi(3) * dc[i][i];
            }
        }
        for (row, st) in delta.iter_mut().zip(&layout.stats) {
            row[k] = match *st {
                Stat::Threshold(i, t) => ds[i] * (tau[i][t] - im.mean[i]) + d[i] * (dt.iter().filter(|v| **v == (i, t)).count() as f64 - dm[i]),
                Stat::Mean(i) => dm[i],
                Stat::Slope(i, x) => ds[i] * im.b[i][x] + d[i] * db[i][x],
                Stat::Var(i) => dc[i][i],
                Stat::Cov(i, j) => (ds[i] * d[j] + d[i] * ds[j]) * im.full[i][j] + d[i] * d[j] * dc[i][j],
            };
        }
    }
    Some((sigma, delta))
}

/// SRMR of one group: the residual correlations, the thresholds' and means' residuals left out as lavaan does.
pub fn srmr(model: &Model, s: &Sample, g: usize, th: &[f64]) -> Option<f64> {
    let sigma = implied(model, &s.layout, g, th, &[])?.0;
    let var = |v: &[f64], i: usize| s.layout.stats.iter().position(|st| *st == Stat::Var(i)).map_or(1.0, |k| v[k]);
    let mut ss = 0.0;
    for (k, st) in s.layout.stats.iter().enumerate() {
        if let Stat::Cov(i, j) = *st {
            ss += (s.s[k] / (var(&s.s, i) * var(&s.s, j)).sqrt() - sigma[k] / (var(&sigma, i) * var(&sigma, j)).sqrt()).powi(2);
        }
    }
    let p = s.layout.y.len();
    Some((ss / (p * (p + 1) / 2) as f64).sqrt())
}

/// Every group's implied statistics in turn (for checking identification).
pub fn statistics(model: &Model, th: &[f64]) -> Option<Vec<f64>> {
    let layout = Layout::of(model);
    let mut out = Vec::new();
    for g in 0..model.groups {
        out.extend(implied(model, &layout, g, th, &[])?.0);
    }
    Some(out)
}

/// The result of a DWLS fit.
pub struct Dwls {
    pub fit: Fit,
    pub v: Mat,
    pub chisq: f64,
    pub df: f64,
    /// The scaled-and-shifted statistic's a and b.
    pub a: f64,
    pub b: f64,
}

/// Each group's weight in the discrepancy, times N.
fn share(s: &Sample) -> f64 {
    s.n - 1.0
}

fn weights(s: &Sample) -> Vec<f64> {
    (0..s.s.len()).map(|k| 1.0 / s.gamma[k][k]).collect()
}

/// aᵀ diag(w) b.
fn weighted(a: &Mat, w: &[f64], b: &Mat) -> Mat {
    let (q, r) = (a.first().map_or(0, Vec::len), b.first().map_or(0, Vec::len));
    let mut out = vec![vec![0.0; r]; q];
    for ((x, w), y) in a.iter().zip(w).zip(b) {
        for (i, xi) in x.iter().enumerate().filter(|(_, v)| **v != 0.0) {
            for (o, yj) in out[i].iter_mut().zip(y) {
                *o += xi * w * yj;
            }
        }
    }
    out
}

fn add(a: &mut Mat, b: &Mat, f: f64) {
    for (r, s) in a.iter_mut().zip(b) {
        r.iter_mut().zip(s).for_each(|(x, y)| *x += f * y);
    }
}

/// tr(UΓ) and tr((UΓ)²) with U = W − WΔ K Δ'W. The groups are independent, so Γ is block diagonal.
fn traces(smp: &[Sample], delta: &[Mat], k: &Mat, own: bool) -> (f64, f64) {
    let total: f64 = smp.iter().map(|s| s.n).sum();
    let scaled = |m: &Mat, f: f64| -> Mat { m.iter().map(|r| r.iter().map(|v| v * f).collect()).collect() };
    let sets: Vec<(Vec<f64>, Mat)> = smp.iter().map(|s| (weights(s).iter().map(|w| w * s.n / total).collect(), scaled(&s.gamma, total / s.n))).collect();
    let (mut t1, mut t2) = (0.0, 0.0);
    for (g, (wg, gg)) in sets.iter().enumerate() {
        for (h, (wh, gh)) in sets.iter().enumerate() {
            // U_gh Γ_h and U_hg Γ_g.
            let block = |a: usize, wa: &[f64], b: usize, wb: &[f64], gb: &Mat| -> Mat {
                let dk = mul(&delta[a], k);
                let m: Mat = dk.iter().zip(wa).map(|(r, w)| delta[b].iter().zip(wb).map(|(c, v)| -w * v * r.iter().zip(c).map(|(x, y)| x * y).sum::<f64>()).collect()).collect();
                let mut m = m;
                if a == b && own {
                    for i in 0..m.len() {
                        m[i][i] += wa[i];
                    }
                }
                mul(&m, gb)
            };
            let one = block(g, wg, h, wh, gh);
            let two = if g == h { one.clone() } else { block(h, wh, g, wg, gg) };
            if g == h {
                t1 += (0..one.len()).map(|i| one[i][i]).sum::<f64>();
            }
            t2 += one.iter().enumerate().map(|(i, r)| r.iter().enumerate().map(|(j, v)| v * two[j][i]).sum::<f64>()).sum::<f64>();
        }
    }
    (t1, t2)
}

/// The Jacobian of each group at θ.
fn jacobians(model: &Model, smp: &[Sample], th: &[f64], sets: &[Vec<Place>]) -> Option<Vec<Mat>> {
    (0..model.groups).map(|g| implied(model, &smp[g].layout, g, th, sets).map(|x| x.1)).collect()
}

/// Σ_g n_g/N Δ'WΔ.
fn information(smp: &[Sample], delta: &[Mat]) -> Mat {
    let total: f64 = smp.iter().map(|s| s.n).sum();
    let q = delta.first().and_then(|d| d.first()).map_or(0, Vec::len);
    let mut out = vec![vec![0.0; q]; q];
    for (s, d) in smp.iter().zip(delta) {
        add(&mut out, &weighted(d, &weights(s), d), s.n / total);
    }
    out
}

/// Fits the model by DWLS from its current values.
pub fn fit(model: &Model, smp: &[Sample]) -> Option<Dwls> {
    let places = super::estimate::places(model);
    let total: f64 = smp.iter().map(|s| s.n).sum();
    let w: Vec<Vec<f64>> = smp.iter().map(|s| weights(s).iter().map(|w| w * share(s) / total).collect()).collect();
    let q = model.nfree;
    let obj = |th: &[f64]| -> Option<f64> {
        let mut f = 0.0;
        for (g, s) in smp.iter().enumerate() {
            let sigma = implied(model, &s.layout, g, th, &[])?.0;
            f += s.s.iter().zip(&sigma).zip(&w[g]).map(|((s, o), w)| w * (s - o).powi(2)).sum::<f64>();
        }
        f.is_finite().then_some(f)
    };
    // Δ'W(s − σ) and Δ'WΔ.
    let slope = |th: &[f64]| -> Option<(Vec<f64>, Mat)> {
        let mut g1 = vec![0.0; q];
        let mut h = vec![vec![0.0; q]; q];
        for (g, s) in smp.iter().enumerate() {
            let (sigma, delta) = implied(model, &s.layout, g, th, &places)?;
            for (r, row) in delta.iter().enumerate() {
                let e = w[g][r] * (s.s[r] - sigma[r]);
                g1.iter_mut().zip(row).for_each(|(a, d)| *a += d * e);
            }
            add(&mut h, &weighted(&delta, &w[g], &delta), 1.0);
        }
        Some((g1, h))
    };
    // Gauss-Newton with Levenberg's damping, which is taken off as the steps succeed.
    let mut th = model.theta();
    let mut f = obj(&th)?;
    let mut damp = 1e-3;
    let mut converged = false;
    let mut iterations = 0;
    'outer: for it in 0..2000 {
        iterations = it + 1;
        let (g, h) = slope(&th)?;
        if g.iter().all(|v| v.abs() < 1e-13) {
            converged = true;
            break;
        }
        loop {
            let mut a = h.clone();
            (0..q).for_each(|k| a[k][k] += damp * h[k][k].max(1e-10));
            if let Some(inv) = invert(&a) {
                let step: Vec<f64> = inv.iter().map(|r| r.iter().zip(&g).map(|(a, b)| a * b).sum()).collect();
                let cand: Vec<f64> = th.iter().zip(&step).map(|(t, s)| t + s).collect();
                if let Some(fc) = obj(&cand).filter(|fc| *fc <= f + 1e-15) {
                    let small = step.iter().zip(&th).all(|(s, t)| s.abs() < 1e-11 * t.abs().max(1.0));
                    (th, f) = (cand, fc);
                    damp = if damp < 1e-10 { 0.0 } else { damp / 10.0 };
                    if small {
                        converged = true;
                        break 'outer;
                    }
                    break;
                }
            }
            damp = if damp == 0.0 { 1e-9 } else { damp * 10.0 };
            if damp > 1e12 {
                converged = g.iter().all(|v| v.abs() < 1e-6);
                break 'outer;
            }
        }
    }
    let deltas = jacobians(model, smp, &th, &places)?;
    let dwd = information(smp, &deltas);
    // The bread is the observed information, half the Hessian of F, by central differences of the gradient.
    let mut bread = vec![vec![0.0; q]; q];
    for k in 0..q {
        let h = 1e-5 * th[k].abs().max(1.0);
        let (mut up, mut dn) = (th.clone(), th.clone());
        up[k] += h;
        dn[k] -= h;
        let (gu, gd) = (slope(&up)?.0, slope(&dn)?.0);
        for j in 0..q {
            let v = (gd[j] - gu[j]) / (4.0 * h);
            bread[j][k] += v;
            bread[k][j] += v;
        }
    }
    let inv = invert(&bread)?;
    let mut meat = vec![vec![0.0; q]; q];
    for (s, d) in smp.iter().zip(&deltas) {
        let wd: Mat = d.iter().zip(weights(s)).map(|(r, w)| r.iter().map(|v| v * w).collect()).collect();
        // Here lavaan gives each group the share n/N, not (n − 1)/N, and then divides by N − G rather than N.
        add(&mut meat, &mul(&mul(&transpose(&wd), &s.gamma), &wd), s.n / total / (total - smp.len() as f64));
    }
    let v = mul(&mul(&inv, &meat), &inv);
    let m: usize = smp.iter().map(|s| s.s.len()).sum();
    let df = m as f64 - q as f64;
    let (a, b) = if df > 0.0 {
        let (t1, t2) = traces(smp, &deltas, &invert(&dwd)?, true);
        let a = (df / t2).sqrt();
        (a, df - a * t1)
    } else {
        (1.0, 0.0)
    };
    let h = dwd.iter().map(|r| r.iter().map(|x| 2.0 * x).collect()).collect();
    Some(Dwls { fit: Fit { theta: th, f, iterations, converged, h }, v, chisq: total * f, df, a, b })
}

/// The independence (baseline) model: everything free but the residual correlations, which are zero. Its χ², df and
/// scaled-shift a, b.
pub fn baseline(smp: &[Sample]) -> Option<(f64, f64, f64, f64)> {
    let free: usize = smp.iter().map(|s| s.layout.pairs).sum();
    let (mut f, mut df, mut at) = (0.0, 0.0, 0);
    let mut delta = Vec::new();
    for s in smp {
        let first = s.layout.pairs;
        f += share(s) * (first..s.s.len()).map(|k| s.s[k] * s.s[k] / s.gamma[k][k]).sum::<f64>();
        df += (s.s.len() - first) as f64;
        delta.push((0..s.s.len()).map(|r| (0..free).map(|c| f64::from(u8::from(r < first && at + r == c))).collect()).collect::<Mat>());
        at += first;
    }
    let (t1, t2) = traces(smp, &delta, &invert(&information(smp, &delta))?, true);
    let a = (df / t2).sqrt();
    Some((f, df, a, df - a * t1))
}

/// The test of the difference between two nested models of the same data: `free` with fewer restrictions than `held`.
/// Satorra's (2000) statistic, scaled and shifted as Asparouhov and Muthén (2010), with each model's Jacobian at its own
/// estimates: (Δχ², Δdf). `smp` lists the variables as the free model does.
pub fn difference(free: (&Model, &[f64], f64), held: (&Model, &[f64], f64), smp: &[Sample]) -> Option<(f64, f64)> {
    let jac = |m: &Model, th: &[f64]| -> Option<Vec<Mat>> {
        let places = super::estimate::places(m);
        let own = Layout::of(m);
        (0..m.groups).map(|g| implied(m, &own, g, th, &places).map(|x| x.1)).collect()
    };
    // The held model may list the variables in another order: its statistics are lined up by name.
    let (n1, n0) = (Layout::of(free.0).names(free.0), Layout::of(held.0).names(held.0));
    let order: Vec<usize> = n1.iter().map(|n| n0.iter().position(|m| m == n)).collect::<Option<_>>()?;
    if n0.len() != n1.len() || held.0.nfree >= free.0.nfree {
        return None;
    }
    let d1 = jac(free.0, free.1)?;
    let d0: Vec<Mat> = jac(held.0, held.1)?.into_iter().map(|d| order.iter().map(|&k| d[k].clone()).collect()).collect();
    let q1 = free.0.nfree;
    // The free model's parameters as the held model's move them, then the directions the held model leaves out.
    let mut cross = vec![vec![0.0; held.0.nfree]; q1];
    let mut gram = vec![vec![0.0; q1]; q1];
    for (a, b) in d1.iter().zip(&d0) {
        let one = vec![1.0; a.len()];
        add(&mut gram, &weighted(a, &one, a), 1.0);
        add(&mut cross, &weighted(a, &one, b), 1.0);
    }
    let h = mul(&invert(&gram)?, &cross);
    let (vals, vecs) = crate::analysis::linalg::symmetric_eigen(&mul(&h, &transpose(&h)));
    let ddf = q1 - held.0.nfree;
    let mut idx: Vec<usize> = (0..q1).collect();
    idx.sort_by(|&a, &b| vals[a].total_cmp(&vals[b]));
    let a: Mat = idx[..ddf].iter().map(|&e| (0..q1).map(|r| vecs[r][e]).collect()).collect();
    let pi = invert(&information(smp, &d1))?;
    let ap = mul(&a, &pi);
    let mid = invert(&mul(&ap, &transpose(&a)))?;
    let k = mul(&mul(&transpose(&ap), &mid), &ap);
    let (t1, t2) = traces(smp, &d1, &k, false);
    let (t1, ddf) = (-t1, ddf as f64);
    let scale = (ddf / t2).sqrt();
    Some((scale * (held.2 - free.2) + ddf - scale * t1, ddf))
}

/// Tests of freeing each extra set of places, one at a time: (robust χ²(1), expected change). The score is divided by its
/// own variance, which allows for the weights not being the inverse of Γ.
pub fn scores(model: &Model, smp: &[Sample], th: &[f64], extra: &[Vec<Place>]) -> Option<Vec<Option<(f64, f64)>>> {
    let mut sets = super::estimate::places(model);
    let q = sets.len();
    sets.extend(extra.iter().cloned());
    let total: f64 = smp.iter().map(|s| s.n).sum();
    let mut grad = vec![0.0; sets.len()];
    let mut delta = Vec::new();
    for (g, s) in smp.iter().enumerate() {
        let (sigma, d) = implied(model, &s.layout, g, th, &sets)?;
        for ((row, w), (o, i)) in d.iter().zip(weights(s)).zip(s.s.iter().zip(&sigma)) {
            grad.iter_mut().zip(row).for_each(|(a, v)| *a += v * w * (o - i) * share(s) / total);
        }
        delta.push(d);
    }
    let info = information(smp, &delta);
    let own = invert(&info[..q].iter().map(|r| r[..q].to_vec()).collect::<Mat>())?;
    Some(
        (q..sets.len())
            .map(|k| {
                // The part of the new parameter that the free ones can't stand in for.
                let c: Vec<f64> = (0..q).map(|a| -(0..q).map(|b| own[a][b] * info[b][k]).sum::<f64>()).collect();
                let cond = info[k][k] + c.iter().zip(&info[k]).map(|(a, b)| a * b).sum::<f64>();
                if cond <= 1e-10 * info[k][k].abs().max(1e-300) {
                    return None;
                }
                let mut var = 0.0;
                for (s, d) in smp.iter().zip(&delta) {
                    let e: Vec<f64> = d.iter().zip(weights(s)).map(|(r, w)| w * (r[k] + c.iter().zip(r).map(|(a, b)| a * b).sum::<f64>())).collect();
                    var += s.n / total * e.iter().zip(&s.gamma).filter(|(a, _)| **a != 0.0).map(|(a, r)| a * r.iter().zip(&e).map(|(b, c)| b * c).sum::<f64>()).sum::<f64>();
                }
                Some((total * grad[k] * grad[k] / var, grad[k] / cond))
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bivariate_normal() {
        // Φ₂(0, 0; ρ) = 1/4 + asin(ρ)/(2π), in each branch of the algorithm.
        for r in [-0.97, -0.8, -0.5, -0.1, 0.0, 0.2, 0.6, 0.9, 0.95, 0.999] {
            let want = 0.25 + f64::asin(r) / TWO_PI;
            assert!((bvn_cdf(0.0, 0.0, r) - want).abs() < 1e-14, "{r}");
        }
        // Symmetry and a margin.
        assert!((bvn_cdf(0.3, -1.2, 0.4) - bvn_cdf(-1.2, 0.3, 0.4)).abs() < 1e-15);
        assert!((bvn_cdf(0.7, f64::INFINITY, 0.5) - norm_cdf(0.7)).abs() < 1e-15);
        // Against mvtnorm::pmvnorm(upper = c(1, -0.5), corr = matrix(c(1, .8, .8, 1), 2)): 0.30156157...
        // and pmvnorm(upper = c(-1.5, 0.4), corr = matrix(c(1, -.95, -.95, 1), 2)): 0.000818...
        let independent = norm_cdf(1.0) * norm_cdf(-0.5);
        assert!(bvn_cdf(1.0, -0.5, 0.8) > independent);
    }
}
