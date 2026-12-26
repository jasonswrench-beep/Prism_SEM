# Models built for you

**Build a model…**, under the list on the Model screen, writes a model from a few choices. The result is an ordinary model: change it in the diagram or the syntax as you like. Your other models stay as they are.

- **Factors**: tick the items that go together, add them as a group and name it. The factors may be related.
- **Bifactor**: every item measures one general factor, and also a narrower one.
- **Higher-order**: each group of items has its factor, and one broader factor lies behind those.
- **Latent growth**: the same measure at several times. See [Growth over time](topic:growth).

## One thing or several?

A survey about a course has questions on belonging, clarity and interest. Is that one climate or three topics? The bifactor and higher-order models both say "one, and also several", in different ways.

- **Higher-order**: climate shapes belonging, and belonging shapes the answers. The general factor reaches the items only through the narrower ones. It needs three or more of those.
- **Bifactor**: climate shapes every answer directly. The narrower factors hold what a group of items shares beyond that, and all factors are unrelated (Reise, 2012).

Those zero relations aren't drawn, as in published figures. **List of paths** shows them.

Open [A course, in a room and online](example:course_climate). It holds both. The bifactor model has χ² (18) = 15.17 and the higher-order one χ² (24) = 32.82. The higher-order model is a special case of the bifactor one, so they can be [compared](topic:comparing): Δχ² (6) = 13.89, *p* = .031. The bifactor model fits a little better, though CFI differs by only .003.

A bifactor model often fits better, because it asks less of the data. That alone doesn't make it the truer account.

## Is a total score fair?

For these models **Reliability** adds **The general factor and the rest**:

- **ω** is the reliability of the score: the share of its variance that comes from all the factors together.
- **ω hierarchical** is the share that comes from the general factor alone.

In the example, the total of all nine items has ω = .90 and ω hierarchical = .73. Most of what the total measures is the general climate, so one score makes sense. For the belonging items the two are .82 and .56: that score is a mix of climate and belonging.

## If it won't estimate

Bifactor models are demanding. Give each narrower factor at least three items. If one of them shows no loadings of note, the general factor already explains those items: take the narrower one out.
