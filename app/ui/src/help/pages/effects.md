# Direct, indirect and total effects

If support lowers stress and stress raises burnout, then support has an **indirect** effect on burnout, through stress. Its **direct** effect is any other path from support to burnout. The **total** effect is both together.

The **Effects** section works these out for every pair, with no labels needed. When there are several routes, the indirect effect is their sum. To single out one route, label its paths and define it:

```
stress  ~ a*support
burnout ~ b*stress + c*support
indirect := a*b
```

## Is there an indirect effect?

Look at its interval. If it leaves out zero, the data support an indirect effect. In the [work support example](example:work_support) it is −0.418, 95% CI [−0.556, −0.297].

You don't need the total effect to be significant first. And avoid "full" and "partial" mediation as conclusions: whether the direct path reaches significance depends on your sample size. Report the direct and indirect effects with their intervals.

## What effects can tell you

The arrows are your assumptions. The model estimates how large the effects are *if the arrows are right*, and good fit doesn't show that they are.

- Reversing an arrow often gives exactly the same fit.
- A cause of both variables that you left out shows up as a path between them.
- When everything was measured at one time, a mediation model can be badly off, even about the direction (Maxwell & Cole, 2007).

An experiment, measures taken at several times, or a strong argument for the order makes the claim. Words such as "predicts" and "is consistent with" are honest about the rest.
