class A {
  String first =
      \u0022""
      a
        b""";
  String second =
      "\u0022"
      a
        b""";
  String third =
      ""\u0022
      a
        b""";
  String all =
      \u0022\u0022\u0022
      a
        b""";
  String repeated =
      \uuu0022""
      a
        b""";
  String plain =
      """
      a
        b\
      """;
  String comment =
      \u0022""
      a
        b"""; // c
  int length =
      \u0022""
      a
        b"""
          .length();
  String closed =
      \u0022""
      a
   \u0022\u0022\u0022;
  String sum =
      x
          + \u0022""
      a
        b"""
          + "s";

  @B(
      \u0022""
      a
        b""")
  int annotated;

  String[] array = {
    \u0022""
      a
        b""",
    "s"
  };

  String f() {
    g(
        \u0022""
  a
   b
  """,
        1);
    return \u0022""
  あ
	"b" ;
""";
  }
}
