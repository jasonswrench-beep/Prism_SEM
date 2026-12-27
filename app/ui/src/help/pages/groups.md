# Comparing groups

Is the model the same for people taught in a room and online? For two countries? A model can be fitted to several groups at once, and you decide what must be equal between them.

Under **Method** on the Model screen, choose a variable in **Compare the groups of**. Text such as `Online` is fine. The results then come once for each group, and the Summary lets you choose which group the diagram shows.

**What is held equal…** gives the things you tick one value for all groups. A model with equal paths, [compared](topic:comparing) with one where they are free, tests whether the paths differ.

## First: do the items mean the same?

Suppose online students score lower on belonging. Perhaps they feel it less. Or perhaps one question, "I know people here", is harder to agree with online whatever you feel. Until you rule that out, a difference in means can't be read. This is called **measurement invariance** (Meredith, 1993).

**Results**, **Invariance** checks it in steps. Each holds more equal and asks whether the model then fits worse:

| Step | Held equal | If it holds, you can compare |
| --- | --- | --- |
| Configural | Nothing, only the same items on the same factors | Nothing yet |
| Thresholds | Where ordinal answers are cut (WLSMV only) | Nothing yet |
| Metric | Loadings too | Paths and covariances of the latent variables |
| Scalar | Intercepts too | Their means |
| Strict | Residual variances too | Sums of the items as well |

Most questions need the scalar step at most. For ordinal items the order follows Wu and Estabrook (2016). Items with two or three answers can't be tested in every step, and a note says what was left out.

## Reading a step

- **Holds**: the χ² difference test isn't significant, and CFI drops by .010 or less.
- **Does not hold**: the test is significant *and* CFI drops by more than .010 (Chen, 2007).
- **Unclear**: the two disagree. With many cases the test finds differences too small to matter; with few it misses large ones. Look at the size of the differences.

## When a step fails

It is often one or two items. **Where the groups differ** lists what the step holds equal, with a test of letting each go. **Let it differ** frees one and runs the steps again.

Free one at a time, only where you can say why the groups would differ, and keep at least two items of every factor equal. This is **partial invariance** (Byrne et al., 1989). Report what you freed.

## An example

Open [A course, in a room and online](example:course_climate), estimate **Three topics, by format**, go to **Invariance** and press **Test invariance**. Thresholds and loadings hold. The scalar step doesn't: Δχ² (6) = 42.37, and CFI drops by .015. At the top of the list is the intercept of `bel3`, "I know people here".

Let it differ, and the step holds: Δχ² (5) = 3.35, *p* = .647. Online students agree less with that item than their sense of belonging would lead you to expect, which makes sense when you never sit next to anyone.

## Then compare the means

**Make this model** copies the model with what held. Estimate it and look under **Intercepts and means**. Latent means are 0 in the first group, and the others are differences from it. Here belonging is 0.18 lower online, *p* = .098, so no clear difference is left. The intercept of `bel3` carried it.
