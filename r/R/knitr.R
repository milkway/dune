#' A knitr engine for SPICE3 decks
#'
#' Loading spice registers a `spice` engine with knitr (when knitr is
#' installed), so an R Markdown or Quarto document can hold a deck in a
#' chunk of its own and plot the results in the R chunks that follow:
#'
#' ````
#' ```{spice rc}
#' rc low-pass
#' vin 1 0 pulse(0 1)
#' r1 1 2 1k
#' c1 2 0 1u
#' .tran 0.1m 5m
#' .end
#' ```
#'
#' ```{r}
#' ggplot2::autoplot(spice_plots(rc)[[1]])
#' ```
#' ````
#'
#' The chunk body is the netlist, title line first, exactly as
#' [spice_run()] takes it as text (`.include` cards are not read from
#' disk; see `spice.includes` below). The engine runs it and assigns the
#' `spice_result` to a variable in the knitting environment.
#'
#' @section A figure in the chunk:
#' The chunk may hold a figure instead of a deck: a pic drawing marked
#' `spice = 1`, as [spice_pic()] takes it. The engine draws it in the
#' document, extracts its netlist and runs it, so the circuit, its
#' picture and its results come from one text:
#'
#' ````
#' ```{spice rc}
#' .PS
#' spice = 1
#' In: (0,1); Out: (2,1)
#' V1: vsource(In, (0,0), PULSE(0 5 0 1u 1u 10m 20m))
#' R1: resistor(In, Out, 1k)
#' C1: capacitor(Out, (2,0), 1u)
#' line from C1.N to V1.N; ground(V1.N)
#' .tran 10u 5m
#' .PE
#' ```
#' ````
#'
#' A body whose first line starts with `.PS` is a figure (a deck's first
#' line is its title); `spice.figure` says so explicitly. The drawing is
#' SVG in an HTML document; for PDF (LaTeX) it is converted to PDF and
#' for other formats to PNG, which needs the rsvg package.
#'
#' @section Chunk options:
#' * `echo`: show the deck (default `TRUE`, as for any chunk).
#' * `spice.output` (or `output`): what the chunk prints. `"tidy"`
#'   (default) prints [spice_tidy()] of the result, as a tibble prints
#'   (its first rows), followed by any notes and parser diagnostics;
#'   `"raw"` prints the result itself (see [spice_run()]: the plots and
#'   their sizes, notes and diagnostics); `"netlist"`, for a figure,
#'   prints the netlist extracted from it. `results = "hide"` prints
#'   nothing. `output` is read only when it is one of these
#'   strings, so Quarto's own `output: false` keeps its meaning.
#' * `spice.figure`: `TRUE` when the body is a figure, `FALSE` when it
#'   is a deck; left out, a body that starts with `.PS` is a figure.
#' * `spice.m4`: for a figure written in m4, the `m4` argument of
#'   [spice_pic()]: `TRUE`, or a list with `include_dirs` (where
#'   Circuit_macros is), `inputs` and `defines`.
#' * `spice.snap`: the `snap` argument of [spice_pic()].
#' * `spice.pic.var`: the name of a variable that receives the
#'   extraction (the `spice_pic`: netlist, diagnostics, overlay map).
#' * `fig.show = "hide"`: do not show the drawing. `fig.cap`,
#'   `out.width`, `fig.align` apply to it as to any figure.
#' * `spice.var`: the name of the variable that receives the result.
#'   Defaults to the chunk label; chunks without a label (knitr's
#'   `unnamed-chunk-N`) assign nothing unless `spice.var` is given.
#'   `spice.var = FALSE` assigns nothing. A label such as `rc-tran` is
#'   used as is, and is then read back as `` `rc-tran` ``.
#' * `spice.options`: a named list passed as `options` to [spice_run()].
#' * `spice.includes`: a named list passed as `includes` to
#'   [spice_run()].
#'
#' @section Errors:
#' A deck that fails to parse, build or simulate stops the knitting
#' with the `spice_error` of [spice_run()], whose message carries the
#' `file:line:col` of the offending card (the chunk body is the file
#' `deck.cir`). With the chunk option `error = TRUE` (or `0`) the
#' message is printed in the document instead and knitting goes on.
#' Note that [knitr::knit()] defaults to `error = TRUE`, while R
#' Markdown and Quarto default to `error = FALSE`.
#'
#' @name spice_knitr
#' @aliases spice-knitr
#' @examplesIf rlang::is_installed("knitr")
#' # The engine knitr calls for a ```{spice} chunk:
#' "spice" %in% names(knitr::knit_engines$get())
NULL

# Called by .onLoad(): register now when knitr is loaded, otherwise as
# soon as it is (spice never loads knitr itself).
register_knitr_engine <- function() {
  if (isNamespaceLoaded("knitr")) {
    set_knitr_engine()
  } else {
    setHook(packageEvent("knitr", "onLoad"), function(...) set_knitr_engine())
  }
  invisible()
}

set_knitr_engine <- function() {
  knitr::knit_engines$set(spice = eng_spice)
}

eng_spice <- function(options) {
  code <- as.character(options$code)
  if (!isTRUE(options$eval)) {
    return(knitr::engine_output(options, code, character()))
  }
  mode <- knitr_output_mode(options)
  figure <- knitr_is_figure(options, code)
  if (identical(mode, "netlist") && !figure) {
    cli::cli_abort(
      "{.code spice.output = \"netlist\"} is for a chunk that holds a figure.",
      class = c("spice_error_input", "spice_error"),
      call = NULL
    )
  }
  # A trailing newline keeps even a one-line body a text netlist.
  deck <- paste0(paste(code, collapse = "\n"), "\n")
  pic <- NULL
  drawing <- NULL
  res <- tryCatch(
    if (figure) {
      m4 <- options[["spice.m4"]]
      pic <- spice_pic(
        deck,
        snap = options[["spice.snap"]],
        includes = options[["spice.includes"]],
        m4 = if (is.null(m4)) FALSE else m4
      )
      if (!identical(options[["fig.show"]], "hide")) {
        drawing <- knitr_drawing(spice_pic_svg(pic), options)
      }
      spice_run(pic, options = options[["spice.options"]])
    } else {
      spice_run(
        deck,
        includes = options[["spice.includes"]],
        options = options[["spice.options"]]
      )
    },
    spice_error = function(e) {
      # error = TRUE, or knitr's numeric equivalent 0, keeps knitting.
      err <- options$error
      if (!(isTRUE(err) || (is.numeric(err) && length(err) == 1L && err == 0))) {
        stop(e)
      }
      e
    }
  )
  if (inherits(res, "spice_error")) {
    out <- paste("Error:", conditionMessage(res))
    return(knitr_figure_output(options, code, drawing, out))
  }
  # The environment knit() evaluates the document in (its `envir`).
  knit_env <- knitr::knit_global()
  var <- knitr_result_var(options)
  if (!is.null(var)) {
    assign(var, res, envir = knit_env)
  }
  pic_var <- options[["spice.pic.var"]]
  if (!is.null(pic_var) && !is.null(pic)) {
    if (!rlang::is_string(pic_var) || !nzchar(pic_var)) {
      cli::cli_abort(
        "Chunk option {.field spice.pic.var} must be a variable name.",
        class = c("spice_error_input", "spice_error"),
        call = NULL
      )
    }
    assign(pic_var, pic, envir = knit_env)
  }
  out <- if (identical(mode, "raw")) {
    utils::capture.output(print(res))
  } else if (identical(mode, "netlist")) {
    strsplit(pic$netlist, "\n", fixed = TRUE)[[1]]
  } else {
    knitr_tidy_lines(res)
  }
  knitr_figure_output(options, code, drawing, out)
}

# A body that is a figure: `spice.figure` says so, or its first line that
# is not blank starts with `.PS` (a deck's first line is its title).
knitr_is_figure <- function(options, code) {
  flag <- options[["spice.figure"]]
  if (!is.null(flag)) {
    if (!rlang::is_bool(flag)) {
      cli::cli_abort(
        "Chunk option {.field spice.figure} must be {.code TRUE} or {.code FALSE}.",
        class = c("spice_error_input", "spice_error"),
        call = NULL
      )
    }
    return(flag)
  }
  lines <- code[nzchar(trimws(code))]
  length(lines) > 0L && startsWith(lines[[1L]], ".PS")
}

# The drawing as a file knitr includes: SVG for HTML, PDF for LaTeX and
# PNG elsewhere (Word, plain Markdown), the last two through rsvg.
knitr_drawing <- function(svg, options) {
  ext <- if (knitr::is_html_output()) {
    "svg"
  } else if (knitr::is_latex_output()) {
    "pdf"
  } else {
    "png"
  }
  if (!identical(ext, "svg") && !requireNamespace("rsvg", quietly = TRUE)) {
    cli::cli_abort(
      c(
        "The drawing of a figure is SVG, and this output format needs it as {toupper(ext)}.",
        i = "Install the {.pkg rsvg} package, or set the chunk option {.code fig.show = \"hide\"}."
      ),
      class = c("spice_error_input", "spice_error"),
      call = NULL
    )
  }
  path <- knitr::fig_path(paste0(".", ext), options)
  dir.create(dirname(path), recursive = TRUE, showWarnings = FALSE)
  raw <- charToRaw(enc2utf8(svg))
  if (identical(ext, "svg")) {
    writeBin(raw, path)
  } else if (identical(ext, "pdf")) {
    rsvg::rsvg_pdf(raw, path)
  } else {
    # twice the SVG's own size: sharp at the size it is shown
    width <- suppressWarnings(as.numeric(sub('.*<svg[^>]*\\swidth="([0-9.]+).*', "\\1", svg)))
    rsvg::rsvg_png(raw, path, width = if (is.finite(width)) 2 * width else NULL)
  }
  path
}

# The chunk's output: the source, the drawing (when there is one) and
# the printed text, each through knitr's own hook.
knitr_figure_output <- function(options, code, drawing, out) {
  if (is.null(drawing)) {
    return(knitr::engine_output(options, code, out))
  }
  parts <- list()
  if (!isFALSE(options$echo)) {
    # a numeric `echo` selects lines, as knitr's own engines do
    shown <- if (is.numeric(options$echo)) code[options$echo] else code
    parts <- c(parts, list(structure(list(src = shown), class = "source")))
  }
  parts <- c(parts, list(knitr::include_graphics(drawing)))
  if (!identical(options$results, "hide") && length(out) > 0L) {
    parts <- c(parts, list(paste0(paste(out, collapse = "\n"), "\n")))
  }
  knitr::engine_output(options, out = parts)
}

knitr_output_mode <- function(options) {
  mode <- options[["spice.output"]]
  if (is.null(mode)) {
    out <- options[["output"]]
    mode <- if (rlang::is_string(out) && out %in% c("tidy", "raw", "netlist")) out else "tidy"
  }
  if (!rlang::is_string(mode) || !mode %in% c("tidy", "raw", "netlist")) {
    cli::cli_abort(
      "Chunk option {.field spice.output} must be {.val tidy}, {.val raw} or {.val netlist}.",
      class = c("spice_error_input", "spice_error"),
      call = NULL
    )
  }
  mode
}

knitr_result_var <- function(options) {
  var <- options[["spice.var"]]
  if (isFALSE(var)) {
    return(NULL)
  }
  if (!is.null(var)) {
    if (!rlang::is_string(var) || !nzchar(var)) {
      cli::cli_abort(
        "Chunk option {.field spice.var} must be a variable name or {.code FALSE}.",
        class = c("spice_error_input", "spice_error"),
        call = NULL
      )
    }
    return(var)
  }
  label <- options$label
  if (!rlang::is_string(label) || !nzchar(label)) {
    return(NULL)
  }
  prefix <- knitr::opts_knit$get("unnamed.chunk.label")
  if (is.null(prefix)) prefix <- "unnamed-chunk"
  if (startsWith(label, paste0(prefix, "-"))) {
    return(NULL)
  }
  label
}

knitr_tidy_lines <- function(res) {
  out <- utils::capture.output(print(spice_tidy(res)))
  if (length(res$notes) > 0L) {
    out <- c(out, paste("note:", res$notes))
  }
  if (nrow(res$diagnostics) > 0L) {
    out <- c(out, res$diagnostics$message)
  }
  out
}
