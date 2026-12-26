# Makes the teaching data that come with Prism SEM. Every value is simulated here; there are no real people in them.
# Run from this folder: Rscript make_data.R
RNGversion("4.0.0")
save <- function(d, file) write.csv(d, file, row.names = FALSE, na = "")
# Answers on a scale from 1 to 7.
seven <- function(x) pmin(7, pmax(1, round(x)))

# Work support, stress and burnout: a mediation model with latent variables.
set.seed(4107)
n <- 350
support <- rnorm(n)
stress <- -.45 * support + rnorm(n, 0, .85)
burnout <- .55 * stress - .12 * support + rnorm(n, 0, .75)
work <- data.frame(id = seq_len(n))
for (j in 1:4) work[[paste0("sup", j)]] <- seven(4.6 + c(1.05, 1, .85, .95)[j] * support + rnorm(n, 0, c(.75, .8, 1, .9)[j]))
for (j in 1:3) work[[paste0("str", j)]] <- seven(3.9 + c(1.05, .95, 1.1)[j] * stress + rnorm(n, 0, c(.8, .85, .75)[j]))
for (j in 1:3) work[[paste0("bur", j)]] <- seven(3.4 + c(1.1, 1, .9)[j] * burnout + rnorm(n, 0, c(.7, .85, .9)[j]))
save(work, "work_support.csv")

# A questionnaire on talk in teams: three related factors, two items worded nearly alike, uneven answers, some skipped.
set.seed(903)
n <- 320
f <- matrix(rnorm(n * 3), n) %*% chol(matrix(c(1, .55, .40, .55, 1, .35, .40, .35, 1), 3))
team <- data.frame(id = seq_len(n))
shared <- rnorm(n, 0, .5)
for (j in 1:4) team[[paste0("open", j)]] <- seven(4.8 + c(1.1, .95, 1, .8)[j] * f[, 1] + rnorm(n, 0, .85))
for (j in 1:4) team[[paste0("lis", j)]] <- seven(4.5 + c(1, 1.05, .9, .85)[j] * f[, 2] + if (j > 2) shared + rnorm(n, 0, .7) else rnorm(n, 0, .85))
for (j in 1:4) team[[paste0("con", j)]] <- seven(1.2 + exp(.45 + .45 * f[, 3] + rnorm(n, 0, .35)) * c(1, 1.1, .9, 1)[j])
gaps <- matrix(runif(n * 12) < .025, n)
team[, -1][gaps] <- NA
save(team, "team_talk.csv")

# Reading scores in four terms: growth, faster for children with more books at home.
set.seed(271)
n <- 240
books <- round(pmax(0, rnorm(n, 25, 12)))
start <- 42 + .16 * (books - 25) + rnorm(n, 0, 6)
gain <- 4.5 + .06 * (books - 25) + rnorm(n, 0, 1.5)
read <- data.frame(id = seq_len(n), books = books)
for (t in 0:3) read[[paste0("read", t + 1)]] <- round(start + gain * t + rnorm(n, 0, 3.2), 1)
save(read, "reading_growth.csv")

# A path model as an article might report it: only the correlations, standard deviations, means and sample size.
set.seed(66)
n <- 212
teaching <- rnorm(n)
interest <- .42 * teaching + rnorm(n, 0, .9)
hours <- .38 * interest + rnorm(n, 0, .92)
grade <- .36 * hours + .22 * interest + rnorm(n, 0, .85)
d <- cbind(teaching = 3.8 + .7 * teaching, interest = 3.4 + .8 * interest, hours = 5.2 + 1.9 * hours, grade = 74 + 9 * grade)
r <- round(cor(d), 2)
lower <- sapply(1:4, function(i) paste(formatC(r[i, 1:i], format = "f", digits = 2), collapse = " "))
writeLines(c(paste(colnames(d), collapse = " "), paste(formatC(apply(d, 2, sd), format = "f", digits = 2), collapse = " "),
  paste(formatC(colMeans(d), format = "f", digits = 2), collapse = " "), n, lower), "class_grades.txt")

# How students find a course: nine items with five answers, three topics that share a general factor, taken by people in a
# room and online. One item (bel3) is harder to agree with online, whatever the feeling of belonging.
set.seed(5520)
n <- 480
format <- rep(c("In person", "Online"), length.out = n)
online <- format == "Online"
general <- rnorm(n)
course <- data.frame(id = seq_len(n), format = format)
five <- function(x, cuts) 1 + rowSums(outer(x, cuts, ">"))
topics <- list(bel = rnorm(n) - .35 * online, cla = rnorm(n), int = rnorm(n) - .2 * online)
cuts <- list(c(-1.7, -.9, 0, 1.1), c(-1.5, -.7, .2, 1.3), c(-1.9, -1.1, -.3, .8))
for (k in 1:3) for (j in 1:3) {
  item <- c(.62, .55, .60)[j] * general + c(.50, .55, .48)[j] * topics[[k]] + rnorm(n, 0, c(.60, .63, .64)[j])
  if (k == 1 && j == 3) item <- item - .55 * online
  course[[paste0(names(topics)[k], j)]] <- five(item, cuts[[j]])
}
save(course, "course_climate.csv")
