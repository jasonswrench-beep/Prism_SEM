# Typing a model

The **Syntax** tab takes one statement on each line, in the notation of the R package lavaan. Most models written for lavaan work here unchanged.

| You type | It means |
| --- | --- |
| `stress =~ str1 + str2 + str3` | stress is measured by the three items |
| `burnout ~ stress + support` | stress and support predict burnout |
| `str1 ~~ str2` | the two covary (for items, their unexplained parts do) |
| `x ~~ x` | the variance of x |
| `y ~ 1` | the intercept of y |
| `indirect := a*b` | a new value worked out from labels |
| `a == b` | hold two labeled paths equal |
| `# a note` | a note to yourself |

A name that is in your data is an observed variable. Any other name becomes a latent variable through `=~`.

## Before a variable

| You type | It means |
| --- | --- |
| `a*x` | call this path `a` |
| `1*x` | fix it at 1 |
| `0*x` | fix it at 0, which takes it out |
| `NA*x` | estimate it, when it would have been fixed |
| `start(0.5)*x` | begin the search at 0.5 |

## A whole model

```
# measurement
support =~ sup1 + sup2 + sup3 + sup4
stress  =~ str1 + str2 + str3
burnout =~ bur1 + bur2 + bur3

# hypothesis
stress  ~ a*support
burnout ~ b*stress + c*support

# effects
indirect := a*b
total    := c + a*b
```

A line may go on to the next when it ends in `+`.

## Mistakes

A line that can't be read is marked in red, and the message says what is wrong. Until you correct it, the diagram shows the model as it was before.

## What is added for you

- The first loading of each latent variable is fixed at 1. To give the latent variables a variance of 1 instead, use **More settings…**.
- Every variance is estimated.
- Latent variables that nothing predicts covary, and so do the unexplained parts of final outcomes.
- The variances and covariances of observed predictors are taken from the data.
