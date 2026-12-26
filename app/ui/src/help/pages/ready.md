# Before you estimate

The list at the right of the Model screen checks the model as you build it. A red triangle must be dealt with. An orange mark is only something to know.

## Every latent variable has a scale

A latent variable has no unit, so one must be given. Usually the first loading is fixed at 1, and the latent variable takes the unit of that item. If you freed that loading, fix another, or fix the variance.

## Identified

Your data supply a certain number of known values: the variances and covariances of the variables in the model. Ten variables give 10 × 11 ÷ 2 = 55. A model can't estimate more than that, and even below it, some models ask questions the data can't answer.

**Degrees of freedom** (df) are the known values left over. They are what make a model testable:

- **More than 0**: the model could turn out wrong, so its fit means something.
- **0**: the model reproduces the data exactly whatever they are. Its paths can be read; its fit can't be tested.
- **Not identified**: more than one set of estimates fits equally well. Prism SEM names the parameters in question.

## Common reasons a model isn't identified

- **A latent variable with one or two items.** Three or more is the rule of thumb. Two can be enough if the latent variable is related to others. For a single item, use the item itself.
- **Arrows in a circle**, such as `y ~ x` and `x ~ y`. Each needs a predictor of its own that the other lacks.
- **A path and a covariance between the same two variables.**

## Not in the data

A name in the model that isn't a variable, usually a typing mistake or a different spelling. Capitals count: `Age` and `age` are two names.
