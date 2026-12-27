# Reading the fit

Fit asks one thing: how close do the covariances your model implies come to those you observed? It doesn't say whether the paths are strong, or whether the model is true. A different model can fit the same data equally well.

| Measure | What it is | Usually called good |
| --- | --- | --- |
| χ² | Tests whether the model fits exactly | a *p* above .05 |
| CFI, TLI | Improvement over a model where nothing is related | .95 or above |
| RMSEA | Misfit for each degree of freedom | .06 or below |
| SRMR | Typical size of a residual correlation | .08 or below |
| AIC, BIC | For [comparing models](topic:comparing) only | lower is better |

## Use the cutoffs as guides

They come from simulations of a few kinds of models (Hu & Bentler, 1999). They are not tests, and a model just past one is not a failure.

- **χ² depends on sample size.** With 1,000 cases it rejects models with trivial flaws. With 80 it passes models with serious ones. Always report it, and don't stop at it.
- **RMSEA is unreliable with few degrees of freedom**, below about 10, or few cases (Kenny et al., 2015). Read its interval: [.000, .110] says you don't know much.
- **High reliability makes misfit easier to see**, so a model with excellent items can look worse than one with poor items.

## When the measures disagree

They look at different things, so this is ordinary. Go to **Residuals** and find which pairs of variables the model gets wrong. See [When a model misses](topic:misfit).

## Which χ² and CFI are shown?

With MLR and MLM, the χ² is the scaled one and CFI, TLI and RMSEA are the robust ones. The **Model fit** table lists both kinds. Report the ones on the Summary and name the method.

## Checks and warnings

- **Convergence**: if the search stopped early, don't use the results. Simplify the model, or check for a variable on a very different scale from the rest, such as income in dollars beside ratings from 1 to 5.
- **Heywood cases**: a negative variance, which can't exist. The model may be wrong, a latent variable may have too few items, or the sample may be too small.
- **Impossible correlations**: a correlation beyond 1, or a set that can't hold together. Two latent variables may really be one.
- **Sample size**: few cases for the number of values estimated.
