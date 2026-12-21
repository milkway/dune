# spice_draw(): a deck written as a figure that extracts back to it.
# Mirrors python/tests/test_draw.py.

rc <- c("rc", "V1 in 0 DC 5", "R1 in out 1k", "C1 out 0 1u", ".op", ".end")

test_that("a deck becomes a figure that runs as the deck", {
  d <- spice_draw(rc)
  expect_s3_class(d, "spice_drawn")
  expect_equal(d$layout, "wired")
  expect_true(is.na(d$subckts))
  expect_length(d$includes, 0L)
  expect_match(d$pic, "R1: resistor(", fixed = TRUE)
  p <- spice_pic(d$pic)
  expect_equal(nrow(p$diagnostics), 0L)
  res <- spice_run(p)
  expect_equal(spice_plots(res)[[1]]$values[["v(out)"]], 5, tolerance = 1e-9)
  expect_match(spice_pic_svg(d$pic), "^<svg")
  expect_output(print(d), "wired layout, 3 elements")
})

test_that("layouts and arguments are checked", {
  expect_equal(spice_draw(rc, layout = "grid")$layout, "grid")
  expect_equal(spice_draw(rc, layout = "grid", columns = 1)$layout, "grid")
  expect_error(spice_draw(rc, layout = "round"))
  expect_error(spice_draw(rc, columns = 0), class = "spice_error_input")
  expect_error(spice_draw(rc, verify = NA), class = "spice_error_input")
  expect_error(spice_draw(rc, subckt_file = ""), class = "spice_error_input")
})

test_that("cards a figure cannot carry are named", {
  err <- expect_error(
    spice_draw(c("t", "U1 a 0 V=1", "R1 a 0 1k", ".end")),
    class = "spice_error_draw"
  )
  expect_s3_class(err, "spice_error")
  expect_equal(err$cards$line, 2L)
  expect_match(conditionMessage(err), "line 2", fixed = TRUE)
})

test_that("subcircuits come apart and the figure still runs", {
  deck <- c(
    "t", ".subckt half a b", "R1 a b 1k", ".ends",
    "V1 1 0 2", "X1 1 2 half", "R2 2 0 1k", ".op", ".end"
  )
  d <- spice_draw(deck, subckt_file = "parts.sub")
  expect_match(d$subckts, ".subckt half", fixed = TRUE)
  expect_named(d$includes, "parts.sub")
  expect_match(d$pic, ".include parts.sub", fixed = TRUE)
  res <- spice_run(spice_pic(d$pic, includes = d$includes))
  expect_equal(spice_plots(res)[[1]]$values[["v(n2)"]], 1, tolerance = 1e-9)
})

test_that("a deck file, and the includes of deck text", {
  dir <- test_tempdir()
  writeLines(".model dm d", file.path(dir, "m.lib"))
  path <- file.path(dir, "d.cir")
  writeLines(c("t", ".include m.lib", "V1 a 0 1", "D1 a 0 dm", ".op", ".end"), path)
  d <- spice_draw(path)
  expect_equal(d$layout, "wired")
  expect_match(d$pic, "D1: diode(", fixed = TRUE)
  expect_error(spice_draw("no-such-deck.cir"), class = "spice_error_io")

  deck <- c("t", ".include m.lib", "V1 a 0 1", "D1 a 0 dm", ".op", ".end")
  expect_error(spice_draw(deck), class = "spice_error_draw")
  d <- spice_draw(deck, includes = list("m.lib" = ".model dm d\n"))
  expect_match(d$pic, ".include m.lib", fixed = TRUE)
})
