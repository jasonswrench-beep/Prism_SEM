# Your first model

Does support at work lower burnout, and does it do so by lowering stress? You will draw that question as a model and answer it with 350 made-up employees.

## 1. Open the data

Choose **Project › Open an example…**, pick **Work support, stress and burnout**, clear **Include the finished models**, and press **Open**.

The **Data** screen shows one row for each person. The items are answers from 1 to 7: `sup1` to `sup4` ask about support, `str1` to `str3` about stress, and `bur1` to `bur3` about burnout. Rest the pointer on a name to read its question. The **Data check** at the right finds nothing to worry about.

## 2. Add the latent variables

Nobody can be asked for their burnout directly. The three burnout items each show a part of it. What they share is a **latent variable**, drawn as an ellipse.

1. Go to the **Model** screen and press **Add a latent variable**.
2. Name it `support`.
3. Press **Latent** above the diagram and click where the next one goes. Name it `stress`.
4. Do the same for `burnout`.

Good places are `support` at the left, `stress` at the top and `burnout` at the right. You can drag them later.

## 3. Say what measures them

1. Click `sup1` under **Variables** at the left. It appears in the diagram as a rectangle, which means it was measured.
2. Add the other nine items the same way.
3. Press **Path**. Click `support`, then `sup1`. An arrow joins them: support is measured by `sup1`.
4. Join `support` to its other three items, `stress` to `str1` to `str3`, and `burnout` to `bur1` to `bur3`.

The first arrow of each latent variable is marked 1. That gives the latent variable a scale: a latent variable has no unit of its own, so it borrows that of its first item.

## 4. Draw your hypothesis

With **Path** still on, click `support` then `stress`, `stress` then `burnout`, and `support` then `burnout`.

Press **Arrange** below the diagram to tidy it.

Now name the two steps of the indirect path, so you can ask about them together. Press **Select** and click the arrow from support to stress. At the right, type `a` as its **Label**. Give the arrow from stress to burnout the label `b`.

The **Syntax** tab shows what you drew as text. Add a line at the end:

```
indirect := a*b
```

That defines the indirect effect: the effect of support on stress, times the effect of stress on burnout.

## 5. Estimate

At the right, **Ready to estimate** says the model is identified, with 32 degrees of freedom. Press **Estimate**.

## 6. Read the results

**Does the model fit?** χ² (32) = 35.63, *p* = .301, CFI = .997, RMSEA = .018, SRMR = .025. The model's account of how the ten items vary together is very close to what was observed. [Reading the fit](topic:fit) explains each measure.

**Are the constructs measured well?** The standardized loadings run from .62 to .84, and the reliability of each latent variable is .82.

**What about the question?** Look at **Direct, indirect and total effects**:

- Support predicts less stress (−.56, standardized), and stress predicts more burnout (.71).
- The indirect effect of support on burnout is −0.42, and its 95% interval runs from about −0.56 to −0.30. It leaves out zero.
- The direct effect of support on burnout is close to zero (.05, *p* = .443).

So these data agree with the idea that support lowers burnout by lowering stress. They don't prove it. Everyone answered once, so the arrows could run another way and fit as well. See [What effects can tell you](topic:effects).

## 7. Take it with you

- **Copy for Word** copies the paragraph and tables.
- **Export diagram…** saves the drawing.
- **Project › Save** keeps the data, the model and the results in one file.

Next: is the direct path needed at all? That is a comparison of two models: see [Comparing models](topic:comparing).
