# Ordinal answers

"Disagree", "neutral", "agree" are in order, but nobody knows whether the steps between them are equally large. Variables like that are **ordinal**. With five or more answers, treating them as plain numbers usually does little harm. With two, three or four, or when most people choose the same end of the scale, use the method made for them.

## Mark them, then choose WLSMV

1. On the Data screen, press **Ordinal variables…** and tick them. **Tick all with 3 to 7 whole values** finds the likely ones.
2. On the Model screen, choose **For ordinal variables (WLSMV)** under **Method**.

Marking alone changes nothing: with the other methods the variable stays a number. An ordinal variable can have 2 to 20 different values. Only variables that something else in the model predicts, such as items, are treated as ordinal. A predictor is used as it is.

## What it does

It imagines a continuous feeling behind each answer. Someone says "agree" once that feeling passes a certain point, a **threshold**. An item with five answers has four thresholds. The model is then fitted to how those feelings go together (Muthén, 1984).

- **Loadings** are read as before, but they concern the feeling and not the number that was ticked.
- **Thresholds** are listed on the Estimates screen. Far apart means that answer covers a lot of ground.
- **χ², CFI, TLI and RMSEA** are the scaled ones. The usual cutoffs were worked out for continuous data and can look too good here, so look at the residuals as well.
- There is no AIC or BIC, because the method has no likelihood.

Cases with a gap are left out. If many answers are missing, compare with MLR and full information.

## Try it

Open [A course, in a room and online](example:course_climate). Nine items with five answers each are marked as ordinal, and its models use WLSMV.

## Answers nobody gave

An answer that very few people chose makes the results unsteady. Join it with its neighbor in your data file, in every group alike, and say so in your report.
