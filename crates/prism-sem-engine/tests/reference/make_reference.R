# Fits every model in cases.json with lavaan and writes reference.json: the values tests/lavaan.rs compares the engine
# with. Run from this folder, after make_data.R: Rscript make_reference.R
# Needs semTools, and lavaan 0.7 or later: 0.6 gives other standard errors with ordinal data and with constraints across groups.
stopifnot(packageVersion("lavaan") >= "0.7")
library(lavaan)
cases <- jsonlite::fromJSON("cases.json", simplifyVector = FALSE)
tight <- list(rel.tol = 1e-13, iter.max = 10000, eval.max = 20000)
nil <- function(x, d) if (is.null(x)) d else x
est_is <- function(s, e) identical(s$estimator, e)
chr <- function(x) as.character(unlist(x))
measures <- c("npar", "chisq", "df", "pvalue", "baseline.chisq", "baseline.df", "cfi", "tli", "rmsea", "rmsea.ci.lower",
  "rmsea.ci.upper", "rmsea.pvalue", "srmr", "aic", "bic", "logl", "unrestricted.logl", "chisq.scaled",
  "chisq.scaling.factor", "pvalue.scaled", "baseline.chisq.scaled", "cfi.scaled", "tli.scaled", "rmsea.scaled", "rmsea.ci.lower.scaled",
  "rmsea.ci.upper.scaled", "rmsea.pvalue.scaled",
  "cfi.robust", "tli.robust", "rmsea.robust", "rmsea.ci.lower.robust", "rmsea.ci.upper.robust")

# lavaan's optimizer can stop a little short of the maximum. Newton steps from its answer (the inverted information times
# the scores) close the gap, and lavaan then works out what it reports at those estimates without optimizing again.
polish <- function(fun, a, f) {
  a$optim.method <- "none"
  a$optim.force.converged <- TRUE
  for (k in 1:4) {
    s <- lavScores(f, ignore.constraints = TRUE, remove.duplicated = FALSE)
    if (is.list(s)) s <- do.call(rbind, s)
    step <- drop(lavInspect(f, "inverted.information") %*% colSums(s, na.rm = TRUE)) / nobs(f)
    pt <- parTable(f)
    i <- pt$free > 0
    pt$est[i] <- pt$est[i] + step[pt$free[i]]
    a$start <- pt
    f <- suppressWarnings(do.call(fun, a))
  }
  if (max(abs(step)) > 1e-8) warning("still moving by ", max(abs(step)))
  f
}

# The same for weighted least squares, by Gauss-Newton steps that keep to the equality constraints.
polish_ls <- function(fun, a, f) {
  a$optim.method <- "none"
  a$optim.force.converged <- TRUE
  all <- function(x) if (is.list(x)) x else list(x)
  for (k in 1:4) {
    D <- all(lavTech(f, "delta")); s <- all(lavTech(f, "wls.obs")); e <- all(lavTech(f, "wls.est")); W <- all(lavTech(f, "wls.v")); n <- nobs_by(f)
    X <- do.call(rbind, D); r <- unlist(s) - unlist(e); w <- unlist(lapply(seq_along(W), function(g) (if (is.matrix(W[[g]])) diag(W[[g]]) else W[[g]]) * (n[g] - 1)))
    pt <- parTable(f)
    id <- pt$plabel[pt$free > 0]
    K <- diag(length(id))
    eq <- pt[pt$op == "==", ]
    at <- function(x) { p <- match(x, id); if (is.na(p)) match(x, pt$label[pt$free > 0]) else p }
    # A parameter that equals a number stays where it is.
    for (j in seq_len(nrow(eq))) { p <- at(eq$lhs[j]); q <- at(eq$rhs[j]); if (!is.na(q)) { K[, p] <- K[, p] + K[, q]; K[, q] <- 0 } else K[, p] <- 0 }
    K <- K[, colSums(abs(K)) > 0, drop = FALSE]
    Z <- X %*% K
    step <- drop(K %*% solve(crossprod(Z, w * Z), crossprod(Z, w * r)))
    i <- pt$free > 0
    pt$est[i] <- pt$est[i] + step[pt$free[i]]
    a$start <- pt
    f <- suppressWarnings(do.call(fun, a))
  }
  if (max(abs(step)) > 1e-8) warning("still moving by ", max(abs(step)))
  f
}
nobs_by <- function(f) lavInspect(f, "nobs")

fit_case <- function(case) {
  s <- case$spec
  d <- read.csv(case$data)
  est <- toupper(nil(s$estimator, "ml"))
  a <- list(model = s$model, data = d, estimator = est, std.lv = nil(s$std_lv, FALSE), fixed.x = nil(s$fixed_x, TRUE))
  a <- c(a, list(control = tight, optim.force.converged = TRUE))
  if (est == "WLSMV") a$ordered <- if (length(s$ordered)) chr(s$ordered) else TRUE
  if (!is.null(s$parameterization)) a$parameterization <- s$parameterization
  if (isTRUE(s$meanstructure)) a$meanstructure <- TRUE
  if (identical(s$missing, "fiml")) a$missing <- "ml"
  if (!is.null(s$group)) a$group <- s$group
  if (length(s$group_equal)) a$group.equal <- chr(s$group_equal)
  if (length(s$group_partial)) a$group.partial <- gsub(" ", "", chr(s$group_partial))
  fun <- if (isTRUE(s$growth)) "growth" else "sem"
  f <- do.call(fun, a)
  if (est == "WLSMV") f <- polish_ls(fun, a, f)
  # (Not for MLM, where the start values would also shift its baseline model.)
  if (!est %in% c("WLSMV", "MLM")) f <- polish(fun, a, f)
  f
}
key <- function(t, gl) paste0(if (length(gl) > 1) ifelse(t$group > 0, paste0(gl[pmax(t$group, 1)], ":"), "") else "", t$lhs, t$op, t$rhs)
reference <- function(case) {
  f <- fit_case(case)
  gl <- lavInspect(f, "group.label")
  pe <- parameterEstimates(f); st <- standardizedSolution(f)
  if (is.null(pe$group)) pe$group <- 1
  if (is.null(st$group)) st$group <- 1
  stopifnot(identical(paste(pe$lhs, pe$op, pe$rhs), paste(st$lhs, st$op, st$rhs)))
  par <- setNames(lapply(seq_len(nrow(pe)), function(i) list(est = pe$est[i], se = pe$se[i], std = st$est.std[i], stdse = st$se[i])), key(pe, gl))
  fm <- fitMeasures(f)
  fm <- fm[intersect(measures, names(fm))]
  r2 <- lavInspect(f, "r2")
  r2 <- if (length(gl) > 1) unlist(lapply(gl, function(g) setNames(r2[[g]], paste0(g, ":", names(r2[[g]]))))) else unlist(r2)
  r <- list(par = par, fit = as.list(fm[is.finite(fm)]), r2 = as.list(r2))
  # Modification indices, for complete-data ML in one group.
  s <- case$spec
  if (is.null(s$group) && is.null(s$missing) && is.null(s$estimator) && !isTRUE(s$growth) && fm[["df"]] > 0) {
    mi <- tryCatch(modindices(f), error = function(e) NULL)
    if (!is.null(mi) && nrow(mi)) { mi <- mi[mi$op %in% c("=~", "~~"), ]; r$mi <- setNames(lapply(seq_len(nrow(mi)), function(i) list(mi = mi$mi[i], epc = mi$epc[i])), paste0(mi$lhs, mi$op, mi$rhs)) }
  }
  # With ordinal data, the scaled ones.
  if (est_is(s, "wlsmv") && is.null(s$group) && fm[["df"]] > 0) {
    mi <- modindices(f); mi <- mi[mi$op %in% c("=~", "~~"), ]
    r$mi <- setNames(lapply(seq_len(nrow(mi)), function(i) list(mi = mi$mi.scaled[i], epc = mi$epc[i])), paste0(mi$lhs, mi$op, mi$rhs))
  }
  # Standardized residuals (each over its standard error), for complete-data ML.
  if (is.null(s$missing) && is.null(s$estimator) && fm[["df"]] > 0) {
    z <- residuals(f, type = "standardized")
    if (length(gl) < 2) z <- list(z)
    r$residual_z <- list()
    for (g in seq_along(z)) {
      m <- z[[g]]$cov
      for (i in rownames(m)) for (j in rownames(m)) if (is.finite(m[i, j]) && abs(m[i, j]) > 1e-3 && abs(m[i, j]) < 1e3)
        r$residual_z[[paste0(if (length(gl) > 1) paste0(g, "."), i, ".", j)]] <- m[i, j]
    }
  }
  r
}
out <- parallel::mclapply(cases, reference, mc.cores = 4, mc.preschedule = FALSE)
names(out) <- vapply(cases, function(case) case$id, "")
stopifnot(!vapply(out, inherits, TRUE, "try-error"))

# Measurement invariance: each step against the one before, by ML and MLR.
d <- read.csv("factors.csv")
three <- "visual =~ w1 + w2 + w3\nverbal =~ w4 + w5 + w6\nspeed =~ w7 + w8 + w9"
steps <- list(character(), "loadings", c("loadings", "intercepts"), c("loadings", "intercepts", "residuals"))
inv <- list()
for (est in c("ML", "MLR")) {
  fits <- lapply(steps, function(e) {
    a <- list(model = three, data = d, group = "site", estimator = est, control = tight, optim.force.converged = TRUE)
    if (length(e)) a$group.equal <- e
    f <- do.call("sem", a); polish("sem", a, f)
  })
  inv[[tolower(est)]] <- lapply(2:4, function(k) { l <- lavTestLRT(fits[[k - 1]], fits[[k]]); list(dchisq = l[2, "Chisq diff"], ddf = l[2, "Df diff"], p = l[2, "Pr(>Chisq)"]) })
}

# With ordinal data, by the scaled and shifted difference test, and the score tests of the equal loadings and thresholds.
o <- read.csv("factors_ordinal.csv")
ordinal_steps <- list(character(), "thresholds", c("thresholds", "loadings"), c("thresholds", "loadings", "intercepts"), c("thresholds", "loadings", "intercepts", "residuals"))
fits <- lapply(ordinal_steps, function(e) {
  a <- list(model = three, data = o, group = "site", estimator = "WLSMV", ordered = TRUE, parameterization = "theta", control = tight, optim.force.converged = TRUE)
  if (length(e)) a$group.equal <- e
  polish_ls("sem", a, suppressWarnings(do.call("sem", a)))
})
inv$wlsmv <- lapply(2:5, function(k) { l <- lavTestLRT(fits[[k - 1]], fits[[k]]); list(dchisq = l[2, "Chisq diff"], ddf = l[2, "Df diff"], p = l[2, "Pr(>Chisq)"]) })
pt <- parTable(fits[[4]]); u <- lavTestScore(fits[[4]])$uni
who <- pt[match(u$rhs, pt$plabel), ]
ordinal_scores <- setNames(lapply(seq_len(nrow(u)), function(i) u$X2.scaled[i]), paste0(who$lhs, who$op, who$rhs))
# An intercept or residual variance that is fixed, as an equality constraint that can be tested.
fixed_score <- function(line, equal) {
  a <- list(model = paste0(three, "\n", line), data = o, group = "site", estimator = "WLSMV", ordered = TRUE, parameterization = "theta", control = tight, optim.force.converged = TRUE, group.equal = equal)
  u <- lavTestScore(polish_ls("sem", a, suppressWarnings(do.call("sem", a))))$uni
  u$X2.scaled[u$lhs == "z"]
}
for (v in c("w2", "w5", "w9")) ordinal_scores[[paste0(v, "~1")]] <- fixed_score(sprintf("%s ~ c(y, z)*1\ny == 0\nz == 0", v), ordinal_steps[[4]])
strict_scores <- list("w5~~w5" = fixed_score("w5 ~~ c(y, z)*w5\ny == 1\nz == 1", ordinal_steps[[5]]))

# Candidate models of the same data: the three factors, with one covariance at 0, and with two more constraints.
nested <- c(three, paste0(three, "\nvisual ~~ 0*speed"), paste0(three, "\nvisual ~~ 0*speed\nverbal ~~ 0*speed\nw4 ~~ v*w4\nw6 ~~ v*w6"))
compared <- list()
for (est in c("ML", "MLR", "MLM")) {
  fits <- lapply(nested, function(m) sem(m, d, estimator = est, control = tight, optim.force.converged = TRUE))
  compared[[tolower(est)]] <- lapply(2:3, function(k) { l <- lavTestLRT(fits[[k - 1]], fits[[k]], method = if (est == "ML") "default" else "satorra.bentler.2001"); list(chisq = l[2, "Chisq diff"], df = l[2, "Df diff"], p = l[2, "Pr(>Chisq)"]) })
}

compared$wlsmv <- local({
  fit <- function(m) { a <- list(model = m, data = o, ordered = TRUE, estimator = "WLSMV", control = tight, optim.force.converged = TRUE); polish_ls("sem", a, do.call("sem", a)) }
  l <- lavTestLRT(fit(three), fit(paste0(three, "\nvisual ~~ 0*speed\nverbal ~~ 0*speed")))
  list(chisq = l[2, "Chisq diff"], df = l[2, "Df diff"], p = l[2, "Pr(>Chisq)"])
})

# The same model from cases and from their covariance matrix, or correlations with standard deviations.
v <- paste0("w", 1:9)
S <- cov(d[v])
g <- sem(three, sample.cov = S, sample.nobs = nrow(d), sample.mean = colMeans(d[v]), meanstructure = TRUE, control = tight, optim.force.converged = TRUE)
pe <- parameterEstimates(g)
matrix_case <- list(n = nrow(d), cor = lapply(1:9, function(i) unname(cov2cor(S)[i, ])), sds = unname(sqrt(diag(S))), means = unname(colMeans(d[v])), chisq = fitMeasures(g)[["chisq"]],
  par = setNames(lapply(seq_len(nrow(pe)), function(i) list(est = pe$est[i], se = pe$se[i])), paste0(pe$lhs, pe$op, pe$rhs)))

# Screening, from the textbook formulas in base R.
k <- read.csv("skewed.csv"); X <- as.matrix(k); n <- nrow(X); p <- ncol(X)
Z <- scale(X, scale = FALSE); G <- Z %*% solve(crossprod(Z) / n) %*% t(Z)
g1 <- function(x) { x <- x - mean(x); m <- function(a) mean(x^a); n <- length(x); m(3) / m(2)^1.5 * sqrt(n * (n - 1)) / (n - 2) }
g2 <- function(x) { x <- x - mean(x); m <- function(a) mean(x^a); n <- length(x); (n - 1) / ((n - 2) * (n - 3)) * ((n + 1) * (m(4) / m(2)^2 - 3) + 6) }
d2 <- mahalanobis(X, colMeans(X), cov(X))
b1 <- sum(G^3) / n^2; b2 <- mean(diag(G)^2)
far <- which(pchisq(d2, p, lower.tail = FALSE) < .001); far <- far[order(-d2[far])]
screening <- list(skewness = lapply(k, g1), kurtosis = lapply(k, g2), b1 = b1, b1_p = pchisq(n * b1 / 6, p * (p + 1) * (p + 2) / 6, lower.tail = FALSE), b2 = b2,
  z = (b2 - p * (p + 2)) / sqrt(8 * p * (p + 2) / n), outlier_rows = as.list(unname(far)), outlier_d2 = as.list(unname(d2[far])))

# Reliability, by semTools where it has the measure and by the textbook formulas in base R where it doesn't.
suppressMessages(library(semTools))
quiet <- function(x) unlist(lapply(x, as.numeric))
rel <- list()
fo <- cfa(three, o, ordered = TRUE)
rel$ordinal <- list(omega = as.list(quiet(compRelSEM(fo))), ave = as.list(AVE(fo)), htmt = htmt(three, o, ordered = paste0("w", 1:9), htmt2 = FALSE)["verbal", "visual"])
fg <- cfa(three, d, group = "site")
rel$groups <- lapply(compRelSEM(fg), function(x) x[["South"]])
bif <- "g =~ i1 + i2 + i3 + i4 + i5 + i6 + i7 + i8 + i9\nh1 =~ i1 + i2 + i3\nh2 =~ i4 + i5 + i6\nh3 =~ i7 + i8 + i9"
fb <- cfa(bif, read.csv("bifactor.csv"), std.lv = TRUE, orthogonal = TRUE, control = tight)
L <- lavInspect(fb, "est")$lambda; Sb <- cov.wt(read.csv("bifactor.csv"), method = "ML")$cov[rownames(L), rownames(L)]
st <- lavInspect(fb, "std")$lambda
rel$bifactor <- list(omega = sum(L %*% t(L)) / sum(Sb), omega_h = sum(L[, 1])^2 / sum(Sb), ecv = sum(st[, 1]^2) / sum(st^2), puc = 27 / 36, h1 = sum(L[1:3, ] %*% t(L[1:3, ])) / sum(Sb[1:3, 1:3]), h1_general = sum(L[1:3, 1])^2 / sum(Sb[1:3, 1:3]))
fs <- cfa(paste0(three, "\nability =~ visual + verbal + speed"), d, control = tight)
e <- lavInspect(fs, "est"); L <- e$lambda[, 1:3]; G <- e$beta[1:3, 4]; Sd <- cov.wt(d[rownames(L)], method = "ML")$cov
rel$second_order <- list(omega = sum(L %*% (G %*% t(G) * e$psi[4, 4] + e$psi[1:3, 1:3]) %*% t(L)) / sum(Sd), omega_h = sum(L %*% G)^2 * e$psi[4, 4] / sum(Sd))

# A Monte Carlo interval of an indirect effect, from two million draws.
med <- sem("m ~ a*x + w\ny ~ b*m + c*x\nab := a*b", read.csv("paths.csv"), control = tight, optim.force.converged = TRUE)
V <- vcov(med)[c("a", "b"), c("a", "b")]; set.seed(1)
D <- matrix(rnorm(4e6), ncol = 2) %*% chol(V)
mc <- as.list(unname(quantile((D[, 1] + coef(med)[["a"]]) * (D[, 2] + coef(med)[["b"]]), c(.025, .975))))

writeLines(jsonlite::toJSON(list(made_with = paste0(R.version.string, ", lavaan ", packageVersion("lavaan")), cases = out, invariance = inv, ordinal_scores = ordinal_scores, strict_scores = strict_scores, reliability = rel, compared = compared, matrix = matrix_case, screening = screening, monte_carlo = mc), auto_unbox = TRUE, digits = NA, na = "null", null = "null", pretty = 1), "reference.json")
