# Drawing a model

An **ellipse** is a latent variable, one you measure through others. A **rectangle** is a variable in your data. A **straight arrow** is a path: the first variable predicts the second or, from a latent variable to an item, is measured by it. A **curved arrow** with two heads is a covariance: the two go together, with no claim about which comes first.

## The tools

| Tool | What it does |
| --- | --- |
| **Select** | Click to select, drag to move. Shift and drag moves a latent variable with its items. |
| **Latent** | Click where a new latent variable goes, then name it. |
| **Observed** | Click where a variable goes, then choose it. Clicking or dragging a name from the list at the left also works. |
| **Path** | Click where the arrow starts, then where it points. |
| **Covariance** | Click the two variables. |

**Arrange** lays the diagram out again. The buttons beside it zoom; the percentage shows the whole diagram.

A path from a latent variable to an observed one means *measured by*. If you meant *predicts*, select the arrow and change its **Meaning**.

## The arrow you select

- **Label**: a name for the path. Paths with the same label are held equal, and labels are how you define indirect effects.
- **Value**: *Free* is estimated from the data. *Fixed at* sets it to a number, such as 0 or 1.
- **Remove** takes it away, as does the Delete key. **Undo** brings it back.

## Gray dashed curves

These are covariances the model includes without your drawing them. Latent variables that nothing predicts are allowed to covary, and so are the unexplained parts of final outcomes. To leave one out, draw it with **Covariance** and fix it at 0.

## The other two views

**Syntax** and **List of paths** show the same model. A change in one shows in all three. A change to the diagram touches only its own part of the text, so your comments and line breaks stay.

**List of paths** is the quickest way to build a model from the keyboard: choose *from*, the relation and *to*, and press **Add**.

## More than one model

**+ New model** starts an empty one, and **Copy** starts from the model you have. Each keeps its own diagram, settings and results. See [Comparing models](topic:comparing).
