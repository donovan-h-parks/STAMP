# Shared by the cases_*.R scripts: each registers reference cases, which are
# written as JSON for the Rust tests in crates/stamp-core/tests/reference_*.rs.
#
# A case is one call of a trusted function on one data set:
#   method    what STAMP calls the method (the Rust test dispatches on it)
#   category  ordinary | too_few | violated | outlier (see README.md)
#   call      the R call, as text, so a reader can repeat it
#   input     the data
#   expected  what the trusted function returned; or
#   refused   its error message, if it would not run
#   warnings  any warnings it gave
suppressMessages(library(jsonlite))
options(digits = 17, warn = 1)
.cases <- list()
# A numeric vector that stays a JSON array even with one element.
v <- function(x) I(as.numeric(x))
case <- function(method, category, id, call, input, expr) {
  stopifnot(category %in% c("ordinary", "too_few", "violated", "outlier", "function", "dataset"))
  warned <- character()
  out <- withCallingHandlers(
    tryCatch(list(expected = expr), error = function(e) list(refused = conditionMessage(e))),
    warning = function(w) { warned <<- c(warned, conditionMessage(w)); invokeRestart("muffleWarning") })
  entry <- c(list(id = paste(method, id, sep = "/"), method = method, category = category, call = call, input = input), out)
  if (length(warned)) entry$warnings <- I(unique(warned))
  .cases[[length(.cases) + 1]] <<- entry
  invisible(NULL)
}
versions <- function(packages) {
  c(list(R = paste(R.version$major, R.version$minor, sep = ".")),
    setNames(lapply(packages, function(p) as.character(packageVersion(p))), packages))
}
write_cases <- function(path, script, packages) {
  ids <- vapply(.cases, function(c) c$id, "")
  if (anyDuplicated(ids)) stop("duplicate case ids: ", paste(ids[duplicated(ids)], collapse = ", "))
  doc <- list(generated_by = script, source = versions(packages), cases = .cases)
  # Compressed (the files are several megabytes of numbers); the tests read
  # the .json.gz. `gzip -dk` shows one.
  out <- gzfile(paste0(path, ".gz"), "w")
  writeLines(toJSON(doc, digits = NA, auto_unbox = TRUE, na = "string", null = "null", pretty = TRUE), out)
  close(out)
  cat(length(.cases), "cases written to", paste0(path, ".gz"), "\n")
}
