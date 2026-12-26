class A {
  String s =
      "A literal that is long enough to pass the column limit of one hundred columns by far, so it wraps"
          + "a	b" + """
          b
          """;
}
