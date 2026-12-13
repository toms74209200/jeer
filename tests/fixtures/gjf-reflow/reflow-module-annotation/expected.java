@Deprecated(
    since =
        "a very long string literal that goes past the column limit of one hundred columns wide,"
            + " yes")
module a.b {
  requires java.base; // The module this one reads, described in words past the limit of the line,

  // and more

  exports a.b;
}
