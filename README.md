<p align="center"><img src="docs/images/prism-sem-banner.webp" alt="Prism SEM" width="720"></p>

# Prism SEM

Draw and test structural equation models.

Prism SEM is being built. So far this repository holds the engine, the part that reads data and fits models. The app
people will use, with its data, model and results screens, comes next. There is nothing to install yet.

## What the engine does

- **Models** in lavaan-style syntax: factor models, path models, full structural models, latent growth, second-order and
  bifactor models, and models with groups.
- **Data** from CSV, Excel, SPSS, Stata and SAS files, or a covariance or correlation matrix from a published paper.
- **Estimation** by maximum likelihood, with robust corrections (MLM, MLR), full-information maximum likelihood for
  missing data, a method for ordinal items (WLSMV), and the bootstrap.
- **Checks before fitting**: whether the model is identified, naming the parameters that aren't, and screening of the
  data for non-normality, outliers and variables that barely vary.
- **Results**: estimates, R², fit, residuals, modification indices, measurement invariance, and direct, indirect and
  total effects with bootstrap or Monte Carlo intervals.

## How it is checked

`cargo test --release` fits 42 reference models to data made for this project and compares the results with the R package
lavaan: estimates to 5 decimals, standard errors and fit to 4 (large statistics to the same number of significant
digits). The references were made with lavaan 0.6-17. For the three models with ordinal items only the estimates and
unscaled fit are compared, because lavaan 0.7 changed the standard errors and the engine follows the newer version.

To make the references again, with R and lavaan installed:

```
cd crates/prism-sem-engine/tests/reference
Rscript make_data.R
Rscript make_reference.R
```

## License

Apache License 2.0. See [LICENSE](LICENSE) and [NOTICE](NOTICE).
