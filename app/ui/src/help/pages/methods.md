# Choosing a method

| Your data | Choose |
| --- | --- |
| Roughly normal, no gaps | Maximum likelihood (ML) |
| Skewed or heavy-tailed | Robust (MLR) |
| Ordered answers, above all with fewer than five | For ordinal variables (WLSMV) |
| Some values missing | Tick **Use cases with missing values**, with ML or MLR |
| You want an interval for an indirect effect | Leave **Monte Carlo** on, or choose the bootstrap |

If you are unsure, MLR with missing values used is a safe choice for most questionnaires.

## Maximum likelihood (ML)

Finds the values that make your data most likely. It assumes the variables are normal together. When they aren't, the estimates are still reasonable, but the standard errors are often too small and χ² too large.

## Robust (MLR and MLM)

The estimates are the same as with ML. The standard errors and χ² are corrected for non-normal data. MLM (Satorra-Bentler) does much the same but needs complete cases; choose it when a journal or an earlier study used it.

## For ordinal variables (WLSMV)

Weighted least squares for variables marked as ordinal, with corrected standard errors and χ². It needs complete cases. See [Ordinal answers](topic:ordinal).

## Missing values

Without the tick, a case with any gap is left out. That wastes answers and can bias the results.

With it, each case contributes what it has. This is *full information maximum likelihood*. It is right when the gaps are unrelated to the missing answers themselves, once the other variables in the model are taken into account (*missing at random*). Gaps that depend on the missing answer itself, such as people hiding a high income, are a problem for any method here.

## Intervals for indirect effects

An indirect effect is a product of two estimates, and its sampling distribution is lopsided. An interval of "estimate ± 1.96 standard errors" ignores that. Two better ones are in **More settings…**:

- **Monte Carlo** (the default) draws from the estimates and their standard errors. It takes a moment.
- **Bootstrap** draws new samples of cases from your data and fits the model to each. It assumes less and takes longer. With it, the standard errors and intervals of every estimate come from the samples. 5,000 samples are usual for a paper.

Both use random numbers. The **seed** makes them repeat exactly, so report it.

## Other settings

- **Compare the groups of**: see [Comparing groups](topic:groups).
- **Give latent variables a variance of 1**: every loading is then estimated. Fit and standardized results stay the same.
- **Estimate means and intercepts**: needed when means matter to your question.
- **Latent growth model**: see [Growth over time](topic:growth).
