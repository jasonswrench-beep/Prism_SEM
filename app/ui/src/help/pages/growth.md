# Growth over time

When the same people are measured several times, a growth model describes the line each person follows: where they start and how fast they change.

Open [Reading over four terms](example:reading_growth): the reading scores of 240 children in four terms.

## Build it

Press **Build a model…**, choose **Latent growth**, and add the measures in order, each with its time. Then choose the shape: **A straight line**, **A curve** (needs four times), or **Whatever the data show**. Predictors of the start and the change can be ticked there too.

## How it is written

```
start =~ 1*read1 + 1*read2 +
  1*read3 + 1*read4
growth =~ 0*read1 + 1*read2 +
  2*read3 + 3*read4
```

The loadings aren't estimated. They are the clock. `growth` counts 0, 1, 2 and 3 terms from the first, so `start` is the score in term 1 and `growth` is the change in each term. If the last measure came a year later instead, its number would be larger.

**Latent growth model** must be ticked in **More settings…**. A built model has it, and so does this example. You need at least three times of measurement, and four make a better test.

## What it says

Estimate **Straight-line growth**. It fits very well: χ² (5) = 1.50, *p* = .914. Look under **Intercepts and means**, and **Variances**:

- **Mean of start**, 42.87: the average score in term 1.
- **Mean of growth**, 4.09: the average child gains about 4 points each term.
- **Variance of growth**, 3.33, *p* < .001: children differ in how fast they gain.

## Why do some grow faster?

**Books at home** adds `books` as a predictor of both. One more book goes with 0.13 points more at the start and 0.06 points more gain each term. With a predictor, the values for `start` and `growth` under **Intercepts and means** are intercepts: those of a child with no books.

## If a straight line doesn't fit

Look at the residuals, then try a curve, or letting the data set part of the clock: `growth =~ 0*read1 + 1*read2 + read3 + read4` lets the pace of change vary between terms. That is what **Whatever the data show** does, on another scale: there the last time is fixed at 1, so `growth` is the change from first to last.
