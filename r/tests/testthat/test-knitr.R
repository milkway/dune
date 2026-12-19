knit_text <- function(text, envir = new.env()) {
  skip_if_not_installed("knitr")
  dir <- test_tempdir()
  input <- file.path(dir, "doc.Rmd")
  writeLines(text, input)
  output <- file.path(dir, "doc.md")
  old <- setwd(dir)
  on.exit(setwd(old), add = TRUE)
  suppressMessages(knitr::knit(input, output, quiet = TRUE, envir = envir))
  list(md = readLines(output), env = envir)
}

rc_chunk <- function(header) {
  c(
    paste0("```{", header, "}"),
    "rc low-pass",
    "vin 1 0 pulse(0 1)",
    "r1 1 2 1k",
    "c1 2 0 1u",
    ".tran 0.5m 5m",
    ".end",
    "```"
  )
}

test_that("the engine is registered with knitr", {
  skip_if_not_installed("knitr")
  expect_true("spice" %in% names(knitr::knit_engines$get()))
})

test_that("a spice chunk runs, echoes the deck and assigns the result", {
  out <- knit_text(c(
    rc_chunk("spice rc"),
    "",
    "```{r}",
    "nrow(spice_tidy(rc)) > 0",
    "```"
  ))
  md <- out$md
  expect_true(any(md == "vin 1 0 pulse(0 1)"))
  expect_true(any(grepl("A tibble", md, fixed = TRUE)))
  expect_true(any(grepl("Transient Analysis", md, fixed = TRUE)))
  expect_true(any(grepl("[1] TRUE", md, fixed = TRUE)))
  expect_s3_class(out$env$rc, "spice_result")
})

test_that("spice.output = 'raw', echo = FALSE and spice.var", {
  out <- knit_text(rc_chunk("spice, echo = FALSE, spice.output = 'raw', spice.var = 'tr'"))
  md <- out$md
  expect_false(any(md == "vin 1 0 pulse(0 1)"))
  expect_true(any(grepl("spice_result", md, fixed = TRUE)))
  expect_false(any(grepl("A tibble", md, fixed = TRUE)))
  expect_s3_class(out$env$tr, "spice_result")
})

test_that("output = 'raw' is honoured; spice.var = FALSE and unlabelled chunks assign nothing", {
  out <- knit_text(c(
    rc_chunk("spice r1, output = 'raw', spice.var = FALSE"),
    rc_chunk("spice")
  ))
  expect_true(any(grepl("spice_result", out$md, fixed = TRUE)))
  expect_length(ls(out$env), 0L)
})

test_that("spice.options reach spice_run()", {
  out <- knit_text(rc_chunk("spice g1, spice.options = list(method = 'gear')"))
  expect_s3_class(out$env$g1, "spice_result")
  expect_error(
    knit_text(rc_chunk("spice g2, error = FALSE, spice.options = list(bogus = 1)")),
    class = "spice_error_options"
  )
})

test_that("a bad deck stops knitting with the span, or prints it with error = TRUE", {
  bad <- c("```{spice bad, error = FALSE}", "title", "r1 1", ".op", ".end", "```")
  expect_error(knit_text(bad), "deck.cir:2", class = "spice_error_parse")
  bad[[1]] <- "```{spice bad, error = TRUE}"
  out <- knit_text(bad)
  expect_true(any(grepl("deck.cir:2", out$md, fixed = TRUE)))
  expect_false(exists("bad", envir = out$env, inherits = FALSE))
})

test_that("an invalid spice.output is an error", {
  expect_error(
    knit_text(rc_chunk("spice x, error = FALSE, spice.output = 'wide'")),
    class = "spice_error_input"
  )
})

test_that("eval = FALSE shows the deck without running it", {
  out <- knit_text(rc_chunk("spice ne, eval = FALSE"))
  expect_true(any(out$md == "vin 1 0 pulse(0 1)"))
  expect_false(exists("ne", envir = out$env, inherits = FALSE))
})

# ---- a figure in the chunk -------------------------------------------

rc_figure <- function(header) {
  c(
    paste0("```{", header, "}"),
    ".PS",
    "spice = 1",
    "In: (0,1); Out: (2,1)",
    "V1: vsource(In, (0,0), PULSE(0 5 0 1u 1u 10m 20m))",
    "R1: resistor(In, Out, 1k)",
    "C1: capacitor(Out, (2,0), 1u)",
    "line from C1.N to V1.N; ground(V1.N)",
    ".tran 10u 5m",
    ".PE",
    "```"
  )
}

test_that("a figure chunk is drawn, extracted, run and assigned", {
  out <- knit_text(c(
    rc_figure("spice rc, spice.pic.var = 'rc_pic'"),
    "",
    "```{r}",
    "round(max(spice_plots(rc)[[1]]$values[['v(out)']]), 2)",
    "```"
  ))
  md <- out$md
  # the source, the drawing and the printed result, in that order
  src <- which(md == "R1: resistor(In, Out, 1k)")
  img <- grep("![", md, fixed = TRUE)
  tib <- grep("A tibble", md, fixed = TRUE)
  expect_length(img, 1L)
  expect_true(src < img && img < tib[[1L]])
  # knitr counts Markdown as HTML: the drawing is the SVG itself
  file <- sub(".*\\((.*)\\).*", "\\1", md[[img]])
  expect_match(file, "rc-1\\.svg$")
  expect_s3_class(out$env$rc, "spice_result")
  expect_s3_class(out$env$rc_pic, "spice_pic")
  expect_match(out$env$rc_pic$netlist, "R1 In Out 1k", fixed = TRUE)
  expect_true(any(grepl("[1] 4.97", md, fixed = TRUE)))
})

test_that("the drawing file is a real picture, SVG in an HTML document", {
  skip_if_not_installed("knitr")
  skip_if_not_installed("rmarkdown")
  skip_if_not(rmarkdown::pandoc_available())
  dir <- test_tempdir()
  input <- file.path(dir, "doc.Rmd")
  writeLines(c("---", "output:", "  html_document:", "    self_contained: false", "---", "", rc_figure("spice rc")), input)
  html <- suppressMessages(rmarkdown::render(input, quiet = TRUE, envir = new.env()))
  svg <- list.files(dir, pattern = "rc-1\\.svg$", recursive = TRUE, full.names = TRUE)
  expect_length(svg, 1L)
  expect_true(startsWith(readLines(svg, n = 1L, warn = FALSE), "<svg"))
  expect_true(any(grepl("rc-1.svg", readLines(html, warn = FALSE), fixed = TRUE)))
})

test_that("spice.output = 'netlist', fig.show = 'hide' and spice.figure", {
  out <- knit_text(rc_figure("spice rc, echo = FALSE, spice.output = 'netlist', fig.show = 'hide'"))
  md <- out$md
  expect_false(any(grepl("![", md, fixed = TRUE)))
  expect_false(any(md == ".PS"))
  expect_true(any(md == "## R1 In Out 1k"))
  expect_true(any(md == "## .tran 10u 5m"))

  # spice.figure = FALSE: the body is a deck, and `.PS` is no deck
  expect_error(
    knit_text(rc_figure("spice rc, error = FALSE, spice.figure = FALSE")),
    class = "spice_error"
  )
  # a deck has no netlist to print, and the flag is TRUE or FALSE
  expect_error(knit_text(rc_chunk("spice rc, error = FALSE, spice.output = 'netlist'")), class = "spice_error_input")
  expect_error(knit_text(rc_figure("spice rc, error = FALSE, spice.figure = 'yes'")), class = "spice_error_input")
})

test_that("a deck chunk is not taken for a figure", {
  out <- knit_text(rc_chunk("spice rc"))
  expect_false(any(grepl("![", out$md, fixed = TRUE)))
  expect_s3_class(out$env$rc, "spice_result")
})

test_that("a figure that does not compile stops, or prints with error = TRUE", {
  bad <- rc_figure("spice rc, error = FALSE")
  bad[[6]] <- "R1: resistor(In, Nowhere, 1k)"
  expect_error(knit_text(bad), class = "spice_error_pic")
  bad[[1]] <- "```{spice rc, error = TRUE}"
  out <- knit_text(bad)
  expect_true(any(grepl("Error:", out$md, fixed = TRUE)))
  expect_null(out$env$rc)
})

test_that("a figure written in m4 takes spice.m4", {
  lib <- file.path(test_tempdir(), "lib")
  dir.create(lib)
  writeLines("define(`pair', `R$1: resistor($2, $3, VALUE)')dnl", file.path(lib, "parts.m4"))
  env <- new.env()
  env$m4 <- list(include_dirs = lib, defines = list(VALUE = "2k"))
  out <- knit_text(c(
    "```{spice fig, spice.m4 = m4, spice.output = 'netlist'}",
    ".PS",
    "include(`parts.m4')dnl",
    "spice = 1",
    "In: (0,1); Out: (2,1)",
    "V1: vsource(In, (0,0), DC 5)",
    "pair(1, In, Out)",
    "C1: capacitor(Out, (2,0), 1u)",
    "line from C1.N to V1.N; ground(V1.N)",
    ".op",
    ".PE",
    "```"
  ), envir = env)
  expect_true(any(out$md == "## R1 In Out 2k"))
  expect_length(grep("![", out$md, fixed = TRUE), 1L)
  expect_s3_class(env$fig, "spice_result")
})
