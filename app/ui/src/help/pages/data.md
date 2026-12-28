# Your data

## Open a file

Press **Open data…** on the Data screen. Prism SEM reads CSV and other text files, Excel workbooks, SPSS files (.sav, .zsav), Stata, SAS (.sas7bdat) and JASP files. It never changes the file it reads.

The file needs one row for each case and one column for each variable, with names in the first row. Names use letters, digits and `_`; other names are changed as they are read, and the screen says so.

- **More than one sheet?** You are asked which to read.
- **Columns run together, or numbers read as text?** Press **Read the file differently…** to set what separates the values, the decimal mark and the encoding. This is offered for text files.
- **Codes for missing answers**, such as 99 or −1: press **Missing-value codes…** and list them, so they are not taken for scores.

A project holds one set of data. Open another file, and Prism SEM asks before it replaces the data your models were made for. **Undo** on the Data screen brings the last data back for as long as the project is open.

No file, only an article? See [Models from a published matrix](topic:matrix).

## The data check

The panel at the right looks at every variable that holds numbers. Once you have a model, it can look at the variables in that model alone. It passes over a column that only numbers the cases, such as `id`.

| It says | What to do |
| --- | --- |
| Cases have missing values | Use full information, so those cases still count. See [Choosing a method](topic:methods). |
| Far from normal | Use the robust method, MLR. |
| Only 3 to 7 whole values | If those are ordered answers, mark them as ordinal. |
| Depart from multivariate normality | The same: MLR allows for it. |
| Hardly varies | Leave the variable out. It holds next to no information. |
| Unusual cases | Look at those rows. Correct mistakes. Don't delete a case only because it is unusual. |

"Far from normal" means a skew beyond 2 or a kurtosis beyond 7 in size. The check for unusual cases uses the Mahalanobis distance, which finds combinations of answers that are rare even when each answer alone is not.

## What kind of variables?

Prism SEM treats a variable as a number on a continuous scale unless you say otherwise. Rating scales are usually treated that way when they have five or more categories, best with the robust method (Rhemtulla et al., 2012). With two, three or four categories the results can mislead. Mark those with **Ordinal variables…** and use the method made for them: see [Ordinal answers](topic:ordinal).

Text variables, such as `North` and `South`, can say which group a case belongs to: see [Comparing groups](topic:groups). To use one as a predictor, code it as numbers first, such as 0 and 1.

## How many cases?

There is no single number. Larger models, weak loadings and missing data need more. Below about 200 cases, be careful with anything but small models, and see whether the checks on the Results screen warn you.
