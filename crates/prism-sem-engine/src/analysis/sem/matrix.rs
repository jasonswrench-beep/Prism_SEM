//! Fitting a model to a published covariance or correlation matrix instead of cases.

use serde::{Deserialize, Serialize};

use super::estimate::{self, Block};
use super::model::{Model, Options};
use super::robust::H1;
use super::{report, syntax, twolevel, Estimator, Missing, Prepared, Spec};
use crate::analysis::common::*;
use crate::analysis::linalg::{cholesky, Mat};
use crate::error::{Error, Result};
use crate::result::{Diagnostic, DiagnosticState, ResultBundle};

/// A matrix as an article prints it. With `sds` the matrix is one of correlations and is turned into covariances.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MatrixData {
    pub variables: Vec<String>,
    /// The lower triangle (each row up to its diagonal) or the whole matrix.
    pub matrix: Mat,
    #[serde(default)]
    pub sds: Option<Vec<f64>>,
    #[serde(default)]
    pub means: Option<Vec<f64>>,
    pub n: usize,
}

fn bad<T>(m: impl Into<String>) -> Result<T> {
    Err(Error::Invalid(m.into()))
}

/// Reads a typed or pasted matrix: a row per line, values separated by spaces, tabs, commas or semicolons, as a lower
/// triangle or whole. A first line of names, or a name at the start of each row, names the variables.
pub fn parse(text: &str) -> Result<(Vec<String>, Mat)> {
    let number = |s: &str| s.replace('\u{2212}', "-").parse::<f64>().ok().filter(|v| v.is_finite());
    let mut names: Vec<String> = Vec::new();
    let mut row_names: Vec<String> = Vec::new();
    let mut rows: Mat = Vec::new();
    for line in text.lines() {
        let cells: Vec<&str> = line.split(|c: char| c.is_whitespace() || c == ',' || c == ';').filter(|s| !s.is_empty()).collect();
        if cells.is_empty() {
            continue;
        }
        if rows.is_empty() && names.is_empty() && cells.iter().all(|c| number(c).is_none()) {
            names = cells.iter().map(|s| s.to_string()).collect();
            continue;
        }
        let skip = usize::from(number(cells[0]).is_none());
        if skip == 1 {
            row_names.push(cells[0].to_string());
        }
        let mut row = Vec::new();
        for c in &cells[skip..] {
            match number(c) {
                Some(v) => row.push(v),
                None => return bad(format!("\"{c}\" in row {} of the matrix isn't a number.", rows.len() + 1)),
            }
        }
        rows.push(row);
    }
    if names.is_empty() {
        names = row_names;
    }
    if names.is_empty() {
        names = (1..=rows.len()).map(|k| format!("v{k}")).collect();
    }
    if names.len() != rows.len() {
        return bad(format!("The matrix has {} rows but {} variable names.", rows.len(), names.len()));
    }
    Ok((names, rows))
}

impl MatrixData {
    /// The full covariance matrix as given (divisor N − 1), checked.
    pub fn covariance(&self) -> Result<Mat> {
        let p = self.variables.len();
        if p == 0 || self.matrix.len() != p {
            return bad(format!("The matrix has {} rows but there are {p} variables.", self.matrix.len()));
        }
        for (k, v) in self.variables.iter().enumerate() {
            if self.variables[..k].contains(v) {
                return bad(format!("Two variables of the matrix are named \"{v}\"."));
            }
        }
        if self.n <= p {
            return bad(format!("The sample size must be larger than the number of variables ({p})."));
        }
        let whole = self.matrix.iter().all(|r| r.len() == p);
        let mut c = vec![vec![0.0; p]; p];
        for (i, r) in self.matrix.iter().enumerate() {
            if !whole && r.len() != i + 1 {
                return bad(format!("Row {} of the matrix has {} values. Give the lower triangle with the diagonal ({} values in this row) or the whole matrix.", i + 1, r.len(), i + 1));
            }
            for j in 0..=i {
                // A difference in the last printed digit is rounding; more than that is a typing error.
                if whole && (r[j] - self.matrix[j][i]).abs() > 1e-6 * (r[i].abs() + self.matrix[j][j].abs()) {
                    return bad(format!("The matrix isn't symmetric: {} with {} is {} in one place and {} in the other.", self.variables[i], self.variables[j], r[j], self.matrix[j][i]));
                }
                c[i][j] = r[j];
                c[j][i] = r[j];
            }
        }
        if let Some(sd) = &self.sds {
            if sd.len() != p || sd.iter().any(|v| !v.is_finite() || *v <= 0.0) {
                return bad(format!("Give one positive standard deviation for each of the {p} variables."));
            }
            if let Some(i) = (0..p).find(|&i| (c[i][i] - 1.0).abs() > 1e-6) {
                return bad(format!("With standard deviations the matrix must hold correlations, but {} has {} on the diagonal instead of 1.", self.variables[i], c[i][i]));
            }
            for i in 0..p {
                for j in 0..p {
                    c[i][j] *= sd[i] * sd[j];
                }
            }
        }
        if self.means.as_ref().is_some_and(|m| m.len() != p || m.iter().any(|v| !v.is_finite())) {
            return bad(format!("Give one mean for each of the {p} variables."));
        }
        if cholesky(&c).is_none() {
            return bad("The matrix is not positive definite, so it can't be the covariance matrix of real data with complete cases. Check it for typing errors.");
        }
        Ok(c)
    }
}

/// The model set up on the matrix, for checking it before estimation or fitting it.
pub fn prepare(data: &MatrixData, spec: &Spec) -> Result<Prepared> {
    let refuse = |what: &str| bad(format!("{what} needs the cases themselves, not a covariance matrix. Use maximum likelihood, or open the data file."));
    match spec.estimator {
        Estimator::Ml => {}
        Estimator::Mlm | Estimator::Mlr => return refuse("A robust estimator"),
        Estimator::Wlsmv => return refuse("Estimation for ordinal indicators"),
        Estimator::Bayes => return refuse("Bayesian estimation"),
    }
    if spec.bootstrap > 0 {
        return refuse("The bootstrap");
    }
    if spec.missing == Missing::Fiml {
        return refuse("Full-information maximum likelihood");
    }
    if spec.group.is_some() || twolevel::is_two_level(&spec.model) {
        return refuse("A model with groups or two levels");
    }
    let given = data.covariance()?;
    let opts = Options { std_lv: spec.std_lv, meanstructure: spec.meanstructure, fixed_x: spec.fixed_x, growth: spec.growth };
    let mut model = Model::build(&syntax::parse(&spec.model)?, &|n| data.variables.iter().any(|v| v == n), &opts, 1)?;
    if model.obs.is_empty() {
        return bad("The model has no observed variables.");
    }
    if model.meanstructure && data.means.is_none() {
        return bad("This model estimates means, so it needs the variables' means as well as their covariances.");
    }
    let at: Vec<usize> = model.obs.iter().map(|o| data.variables.iter().position(|v| v == o).expect("observed")).collect();
    let n = data.n as f64;
    // Maximum likelihood uses the divisor N; published matrices use N − 1.
    let cov: Mat = at.iter().map(|&i| at.iter().map(|&j| given[i][j] * (n - 1.0) / n).collect()).collect();
    let mean: Vec<f64> = at.iter().map(|&i| data.means.as_ref().map_or(0.0, |m| m[i])).collect();
    estimate::start(&mut model, std::slice::from_ref(&cov), std::slice::from_ref(&mean));
    let p = model.p();
    let blocks = vec![Block { group: 0, vars: (0..p).collect(), n, cov: cov.clone(), mean: mean.clone(), rows: Vec::new() }];
    Ok(Prepared { model, blocks, h1: H1 { mean: vec![mean], cov: vec![cov] }, total: data.n, tally: Tally::default(), fiml: false, group_labels: Vec::new(), ordinal: None })
}

pub fn run(data: &MatrixData, spec: &Spec) -> Result<ResultBundle> {
    check_level(spec.level)?;
    let given = data.covariance()?;
    let mut b = report(&prepare(data, spec)?, spec)?;
    b.method_note += " The model was fitted to a covariance matrix rather than to cases, so the data could not be screened.";
    if data.sds.is_none() && (0..data.variables.len()).all(|i| (given[i][i] - 1.0).abs() < 1e-9) {
        b.diagnostics.push(Diagnostic {
            id: "correlations".into(),
            title: "Correlations analyzed as covariances".into(),
            state: DiagnosticState::ReviewNeeded,
            message: "Every variance in the matrix is 1, so it looks like a correlation matrix without standard deviations. The χ² test and the standardized estimates hold for most models, but the standard errors may be wrong. Add the standard deviations if they are published.".into(),
        });
    }
    Ok(b)
}
