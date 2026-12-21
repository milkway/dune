#' Write a netlist as a pic figure
#'
#' The way back from [spice_pic()]: a SPICE deck becomes an
#' [rpic](https://github.com/milkway/rpic-lang) figure marked
#' `spice = 1`, with the deck's elements under their names, values and
#' nodes, its models and its cards. [spice_pic()] reads the same circuit
#' back from the figure, and with `verify` that is checked before the
#' figure is returned.
#'
#' A pic label starts with a capital letter, so a node named `1` is
#' `N1` in the figure and `out` is `Out`; the cards that name a node
#' (`.print v(1)`) follow. Cards a figure cannot carry -- a `B` source,
#' a MOSFET of three nodes, a value with a character pic does not read --
#' are an error that lists them.
#'
#' @param deck The netlist: the path to a deck file, or the netlist as a
#'   character vector, as in [spice_run()].
#' @param layout `"auto"` (the default), `"wired"` or `"grid"`. Wired:
#'   every node is a wire at the height of its place in the circuit,
#'   ground below and supplies on top, and every element stands between
#'   the wires of its nodes. Grid: one element per cell, every pin ending
#'   in the name of its node; always possible. Auto: wired when it can be
#'   made, else grid.
#' @param columns With the grid, the elements per row; `NULL` for a
#'   near-square grid.
#' @param subckt_file The name the figure gives, in its `.include` card,
#'   to the file of the deck's subcircuit definitions.
#' @param includes For a netlist given as text only: the files its
#'   `.include` cards read, as in [spice_run()]. They are read only to
#'   verify.
#' @param verify Read the figure back and compare it with the deck.
#'
#' @return A `spice_drawn`: a list with
#'   * `pic`: the figure, one string;
#'   * `layout`: the layout it has, `"wired"` or `"grid"`;
#'   * `subckts`: the deck's `.subckt` definitions, or `NA` when it has
#'     none. A figure carries cards, not their bodies, so it reads the
#'     definitions with `.include` under the name `subckt_file`;
#'   * `subckt_file`: that name;
#'   * `includes`: what to give [spice_pic()] as `includes` with `pic`: a
#'     named character vector with the subcircuit definitions, or empty;
#'   * `warnings`: a tibble (`line`, the card's line in the deck, and
#'     `text`) of what the drawing leaves out or assumes.
#'
#' @section Errors:
#' A deck that cannot be drawn, or a figure that does not read back as
#' the deck, signals a `spice_error_draw` condition (also a
#' `spice_error`); its `cards` field is a tibble of the cards that stand
#' in the way (`line`, `text`).
#'
#' @seealso [spice_pic()] to extract the figure, [spice_pic_svg()] to
#'   draw it.
#' @export
#' @examples
#' deck <- c(
#'   "RC low-pass",
#'   "V1 in 0 DC 5",
#'   "R1 in out 1k",
#'   "C1 out 0 1u",
#'   ".op",
#'   ".end"
#' )
#' d <- spice_draw(deck)
#' d
#'
#' # The figure runs as the deck does
#' res <- spice_run(spice_pic(d$pic, includes = d$includes))
#' spice_plots(res)[[1]]$values[["v(out)"]]
spice_draw <- function(deck, layout = c("auto", "wired", "grid"), columns = NULL,
                       subckt_file = "subckts.sub", includes = NULL, verify = TRUE) {
  call <- rlang::current_env()
  if (inherits(deck, "spice_pic")) {
    cli::cli_abort(
      "{.arg deck} must be a netlist, not a {.cls spice_pic}: its figure is {.code deck$source}.",
      class = c("spice_error_input", "spice_error"),
      call = call
    )
  }
  layout <- rlang::arg_match(layout, error_call = call)
  d <- check_deck(deck, call = call)
  inc <- check_includes(includes, is_path = d$is_path, call = call)
  if (!is.null(columns) &&
    !(rlang::is_scalar_integerish(columns, finite = TRUE) && columns >= 1)) {
    cli::cli_abort(
      "{.arg columns} must be {.code NULL} or a positive whole number.",
      class = c("spice_error_input", "spice_error"),
      call = call
    )
  }
  if (!rlang::is_string(subckt_file) || !nzchar(subckt_file)) {
    cli::cli_abort(
      "{.arg subckt_file} must be a file name.",
      class = c("spice_error_input", "spice_error"),
      call = call
    )
  }
  if (!rlang::is_bool(verify)) {
    cli::cli_abort(
      "{.arg verify} must be {.code TRUE} or {.code FALSE}.",
      class = c("spice_error_input", "spice_error"),
      call = call
    )
  }

  out <- ffi_draw(
    d$deck, d$is_path, as.character(names(inc)), unname(as.character(inc)),
    layout, if (is.null(columns)) 0L else as.integer(columns), subckt_file, verify
  )
  if (!isTRUE(out$ok)) {
    cards <- draw_notes(out$cards)
    if (identical(out$kind, "io")) {
      cli::cli_abort(
        c("Cannot read the deck.", "x" = "{out$message}"),
        class = c("spice_error_io", "spice_error"),
        kind = "io",
        call = call
      )
    }
    lines <- sprintf("line %d: %s", cards$line, cards$text)
    cli::cli_abort(
      c(
        if (nrow(cards) > 0L) "A figure cannot carry these cards." else "The deck was not drawn.",
        if (nrow(cards) > 0L) rlang::set_names(lines, rep("x", length(lines))) else
          c("x" = "{out$message}")
      ),
      class = c("spice_error_draw", "spice_error"),
      kind = "draw",
      cards = cards,
      call = call
    )
  }
  subckts <- as.character(out$subckts)
  structure(
    list(
      pic = out$pic,
      layout = out$layout,
      subckts = subckts,
      subckt_file = subckt_file,
      includes = if (is.na(subckts)) character() else rlang::set_names(subckts, subckt_file),
      warnings = draw_notes(out$warnings)
    ),
    class = "spice_drawn"
  )
}

draw_notes <- function(x) {
  tibble::tibble(line = as.integer(x$line), text = as.character(x$text))
}

#' @export
print.spice_drawn <- function(x, ...) {
  n <- lengths(regmatches(x$pic, gregexpr("\n[A-Z][A-Za-z0-9_]*: [a-z0-9]+\\(", x$pic)))
  cli::cat_line(
    "<spice_drawn> ", x$layout, " layout, ", n, " element", if (n == 1L) "" else "s",
    if (!is.na(x$subckts)) paste0(", subcircuits for ", x$subckt_file) else ""
  )
  for (i in seq_len(nrow(x$warnings))) {
    cli::cat_line("  warning: line ", x$warnings$line[i], ": ", x$warnings$text[i])
  }
  invisible(x)
}
