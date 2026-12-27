# Comparing models

One model that fits says little. A model that fits better than a serious rival says more.

Open [Work support, stress and burnout](example:work_support). It holds two models:

- **Partial mediation**: support affects burnout through stress and directly.
- **Full mediation**: only through stress. The direct path is gone.

Estimate both, then go to **Results** and **Compare models**.

## The χ² difference test

Full mediation is **nested** in partial mediation: take a path away from the larger model and you have the smaller one. For nested models of the same data, the difference between their χ² values is itself a test. Here Δχ² (1) = 0.59, *p* = .441.

- **A large p**: the simpler model fits about as well. Prefer it, because it says the same with less. That is the case here.
- **A small p**: leaving the path out makes the fit worse. Keep it.

With MLR and MLM the scaled test is used (Satorra & Bentler, 2001), and with WLSMV a scaled and shifted one (Satorra, 2000; Asparouhov & Muthén, 2010). You can't get it by subtracting the χ² values yourself.

Prism SEM can't tell whether two models are nested in every case. If you can't turn one into the other by removing paths, fixing values or holding paths equal, ignore the test.

## AIC and BIC

These work for models that aren't nested too, as long as they use the same variables and cases. Lower is better, and only differences matter. BIC is harder on extra paths than AIC. WLSMV has neither. Here both prefer full mediation: 10,380.4 against 10,381.8, and 10,465.3 against 10,470.5.

## Rivals worth trying

- **One factor instead of several.** In the [team talk example](example:team_talk), putting all twelve items on one factor drops the robust CFI from .987 to .598, so the three factors are clearly needed.
- **A path left out**, to test whether it matters.
- **Two paths held equal**, by giving them the same label.
- **The same in every group.** [Comparing groups](topic:groups) has steps for this that run by themselves.
- **One broad factor behind several**: see [Models built for you](topic:building).

Decide on the rivals before you see the results, and report all of them.

Results marked **out of date** were estimated before a change to the model or the data. Estimate again before you compare.
