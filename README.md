<p align="center"><img src="docs/images/prism-sem-banner.webp" alt="Prism SEM" width="720"></p>

# Prism SEM

Draw and test structural equation models.

**[Download Prism SEM for Windows or Mac](https://github.com/jasonswrench-beep/Prism_SEM/releases/latest)**

This repository holds the engine, which reads data and fits models, and the desktop app around it.

## The app

- **Data**: open a CSV, Excel, SPSS, Stata, SAS or JASP file, or type in a matrix from a published paper, and check the
  variables before modeling them.
- **Model**: draw the model, type it, or fill in a list of paths. The three stay in step, and a change to the diagram
  leaves the rest of what you typed as it was. A checklist says what is missing before the model can be estimated.
  Factor, bifactor, higher-order and latent growth models can be built from a few choices.
- **Results**: fit with notes on reading it, the diagram with estimates, effects, reliability, residuals, modification
  indices, comparisons of the models in a project, a results paragraph, and a report for Word.
- **Ordinal answers and groups**: mark variables as ordinal, fit a model to several groups at once, and test measurement
  invariance step by step, letting single items differ where the groups do.
- **Help**: twenty-three pages beside the work, opened with F1 at the one about the current screen. They start with a first
  model, step by step, and explain how to choose a method and read the results.
- **Examples**: five projects with data made up for learning.

A project (`.psem`) keeps the data, every model and their results in one file. The app makes no network connections.
Starting it with the path of a project or data file opens that file, which is how another program can hand it data.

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

`cargo test --release` fits 57 reference models to data made for this project and compares the results with the R package
lavaan: estimates to 5 decimals, standard errors and fit to 4 (large statistics to the same number of significant
digits). The references were made with lavaan 0.7-4. Robust versions of CFI, TLI and RMSEA aren't given for ordinal data
or for missing data without robust estimation, so those aren't compared.

To make the references again, with R and lavaan 0.7 or later installed:

```
cd crates/prism-sem-engine/tests/reference
Rscript make_data.R
Rscript make_reference.R
```

## Working on it

| Folder | What it is |
| --- | --- |
| `crates/prism-sem-engine` | Reading data, fitting models |
| `crates/prism-sem-app` | Projects, models, results and exports: everything the window can ask for |
| `crates/prism-sem-app/teaching` | The example data, and the R script that makes them |
| `app/ui` | The interface (React) |
| `app/ui/src/help/pages` | The help pages (Markdown) |
| `app/src-tauri` | The desktop window (Tauri) |
| `app/windows` | Trying the installed program on a Windows build machine |
| `app/mac` | Trying the built app on a Mac build machine |

To try the app in a browser, with Rust and Node installed:

```
npm --prefix app/ui ci
npm --prefix app/ui run build
cargo run --release -p prism-sem-app --example serve
```

and open http://127.0.0.1:4327. In a browser, files are opened and saved by typing their paths. For the desktop window,
build the interface as above and run `cargo run` in `app/src-tauri` (Linux needs the WebKitGTK 4.1 development package).

The *Windows test installer* workflow builds an installer on GitHub, installs it there and tries it. It is not signed.

The *Mac app* workflow builds the app for Macs with Apple silicon and macOS 13 or later, and tries it on a GitHub Mac.
Started by hand it also signs and notarizes it, and for a version tag it attaches the disk image to that version's draft
release.

Tests: `cargo test --release`, `npm --prefix app/ui test`, and `cargo test` in `app/src-tauri`.

## License

Apache License 2.0. See [LICENSE](LICENSE) and [NOTICE](NOTICE).
