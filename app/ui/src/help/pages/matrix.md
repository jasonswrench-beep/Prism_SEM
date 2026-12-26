# Models from a published matrix

Most models need only the correlations or covariances of the variables and the number of cases. Articles often print both, so you can check a published model or try a rival to it.

[Grades, from a matrix](example:class_grades) shows how it looks when it is done.

## Enter one

Press **Enter a matrix…** on the Data screen.

1. **Variable names**, in the order of the matrix, with spaces between.
2. **Matrix**: the lower triangle with its diagonal, one line for each variable. A whole matrix works too.
3. **Standard deviations**: needed if you typed correlations. Without them the fit and the standardized estimates hold for most models, but the standard errors may be wrong.
4. **Means**: only for models that use them.
5. **Sample size**: the number of cases the matrix came from.

```
1
.34 1
.10 .45 1
.16 .40 .47 1
```

## What differs

- Results won't match the article to the last digit, because printed correlations are rounded.
- The matrix must be one that real data could give. If a digit was mistyped, or each correlation came from different cases, it may not be, and Prism SEM says so.
- Without the cases there are no robust methods, bootstrap or checks of the data.
