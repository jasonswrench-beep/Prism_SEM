# When a model misses

A poor fit is information. The task is to find where the model goes wrong and to ask why.

Open [A questionnaire on talk in teams](example:team_talk) and estimate **Three factors**. The fit is good by the usual measures: robust CFI = .987, robust RMSEA = .034. But χ² (51) = 69.64, *p* = .042, so something small is off.

## Look at the residuals first

**Residuals** lists, for each pair of variables, the observed correlation minus the one the model implies. Values beyond .10 mark pairs the model explains poorly. Positive means the two go together more than the model says.

## Modification indices

**Modification indices** lists the paths that would improve the fit most if you added them. **MI** is about how much χ² would drop, and **Expected change** is about what the new path would be.

Here the first is `lis3 ~~ lis4`, with an MI of 18.29. Read the items: "People pay attention when I talk" and "People pay attention when others talk". They are worded almost alike, so people answer them alike for a reason that has nothing to do with listening in general. That is a sound reason to let them covary.

1. Choose `lis3 ~~ lis4` beside **Try**.
2. Press **Add it to a copy of the model**. Your planned model stays as it was.
3. Rename the copy, estimate it, and [compare the two](topic:comparing).

The copy fits well: χ² (50) = 52.56, *p* = .375.

## Why not add the others too?

The list always has something on it, because every sample has quirks. Paths added for fit alone tend not to hold in the next sample (MacCallum et al., 1992).

- Add a path only when you could have argued for it beforehand.
- Add one at a time. Each changes the rest of the list.
- Say in your report what you added and why, and call it exploratory.
- Test the changed model on new data if you can.

## Other things to try

- An item that is wrong in many pairs may belong to another latent variable, or to none.
- If whole groups of items are off, you may need another latent variable, or fewer.
- A model that fits badly everywhere needs rethinking, not mending.
