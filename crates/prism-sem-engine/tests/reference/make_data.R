# Makes the datasets the lavaan checks use. Every value is generated here from models written for Prism SEM; no dataset
# that ships with lavaan or another package is used. Run from this folder: Rscript make_data.R
RNGversion("4.0.0")
set.seed(20261226)
save <- function(d, file) write.csv(d, file, row.names = FALSE, na = "")
r4 <- function(d) { n <- sapply(d, is.double); d[n] <- lapply(d[n], round, 4); d }

# Three correlated factors with three indicators each, two sites that differ a little in loadings, means and spread,
# and an observed predictor (age).
n <- 420
site <- rep(c("North", "South"), length.out = n)
s <- as.numeric(site == "South")
age <- round(runif(n, 19, 64))
z <- matrix(rnorm(n * 3), n) %*% chol(matrix(c(1, .45, .35, .45, 1, .30, .35, .30, 1), 3))
fac <- cbind(z[, 1] + .015 * (age - 40), z[, 2] * (1 + .2 * s) + .25 * s, z[, 3] - .01 * (age - 40))
load <- c(1, .85, .7, 1, 1.15, .9, 1, .75, .95)
err <- c(.7, .8, .9, .6, .7, .65, .8, .9, .75)
cf <- data.frame(id = seq_len(n), site = site, age = age)
for (j in 1:9) {
  f <- (j - 1) %/% 3 + 1
  cf[[paste0("w", j)]] <- 4 + .1 * j + (load[j] + ifelse(j == 5, .15 * s, 0)) * fac[, f] + ifelse(j == 3, .4 * s, 0) + rnorm(n, 0, err[j])
}
cf <- r4(cf)
save(cf, "factors.csv")

# The same with values missing by a fixed rule, some depending on age (missing at random given age).
cm <- cf
i <- seq_len(n)
cm$w1[i %% 7 == 0] <- NA
cm$w5[i %% 11 == 3 & age > 30] <- NA
cm$w9[i %% 5 == 1 & i < 200] <- NA
cm[i %% 13 == 4, c("w2", "w3")] <- NA
cm[i %% 17 == 9, paste0("w", 4:9)] <- NA
save(cm, "factors_missing.csv")

# The same indicators as answers on four- and five-point scales, with uneven categories.
co <- cf[, c("id", "site")]
for (j in 1:9) {
  q <- if (j %% 2) c(.12, .4, .75) else c(.1, .3, .6, .85)
  v <- cf[[paste0("w", j)]]
  co[[paste0("w", j)]] <- findInterval(v, quantile(v, q)) + 1L
}
# With them: the predictor, two indicators as they were before they were cut up, and yes-or-no versions of six items;
# and shifts, for groups of unequal size.
co$age <- age; co$shift <- ifelse(co$id %% 3 == 0, "Night", "Day")
co$m8 <- cf$w8; co$m9 <- cf$w9
for (j in 1:6) co[[paste0("b", j)]] <- as.integer(co[[paste0("w", j)]] > 2)
save(co, "factors_ordinal.csv")

# Skewed and heavy-tailed indicators of two factors, for the robust corrections.
n <- 350
e <- function() (rchisq(n, 3) - 3) / sqrt(6)
a <- e(); b <- .5 * a + sqrt(.75) * e()
sk <- r4(data.frame(u1 = a + .7 * e(), u2 = .8 * a + .7 * e(), u3 = .9 * a + .8 * e(), v1 = b + .6 * e(), v2 = 1.1 * b + .9 * e(), v3 = .7 * b + .7 * e()))
save(sk, "skewed.csv")

# A two-wave structural model: support predicts engagement at each wave; the same four items measure engagement twice,
# so their residuals covary across waves.
n <- 260
sup <- rnorm(n)
e1 <- .5 * sup + rnorm(n, 0, .8)
e2 <- .25 * sup + .6 * e1 + rnorm(n, 0, .6)
st <- data.frame(sup1 = sup + rnorm(n, 0, .6), sup2 = .9 * sup + rnorm(n, 0, .7), sup3 = 1.1 * sup + rnorm(n, 0, .7))
u <- matrix(rnorm(n * 4, 0, .4), n)
l <- c(1, .9, 1.2, .8)
for (j in 1:4) st[[paste0("a", j)]] <- 3 + l[j] * e1 + u[, j] + rnorm(n, 0, .5)
for (j in 1:4) st[[paste0("b", j)]] <- 3.2 + l[j] * e2 + u[, j] + rnorm(n, 0, .5)
st <- r4(st)
save(st, "waves.csv")

# Observed variables only: a mediated path model with two outcomes.
n <- 300
x <- rnorm(n); w <- .3 * x + rnorm(n); m <- .5 * x + .2 * w + rnorm(n, 0, .9)
pa <- r4(data.frame(x = x, w = w, m = m, y = .4 * m + .15 * x + rnorm(n, 0, .8), q = .35 * w + .25 * m + rnorm(n, 0, .9)))
save(pa, "paths.csv")

# A bifactor scale: a general factor and three group factors.
n <- 600
g <- rnorm(n); h <- matrix(rnorm(n * 3), n)
bi <- list()
for (j in 1:9) bi[[paste0("i", j)]] <- (.7 + .03 * (j %% 3)) * g + (.5 + .05 * (j %% 3)) * h[, (j - 1) %/% 3 + 1] + rnorm(n, 0, .6)
save(r4(as.data.frame(bi)), "bifactor.csv")

# Four occasions of growth with a predictor of the intercept and slope and a covariate at each occasion.
n <- 320
k <- rnorm(n); lev <- 5 + .4 * k + rnorm(n); slo <- .8 + .2 * k + rnorm(n, 0, .5)
gr <- data.frame(k = k)
for (t in 0:3) { cc <- rnorm(n); gr[[paste0("c", t + 1)]] <- cc; gr[[paste0("t", t + 1)]] <- lev + t * slo + .3 * cc + rnorm(n, 0, .7) }
save(r4(gr), "growth.csv")
