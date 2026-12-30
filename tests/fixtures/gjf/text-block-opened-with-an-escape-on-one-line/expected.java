class A {
  String s = \u0022""\u000aa""";
  String e = \u0022""\u000a""";
  int n = \u0022"" \u000aa""".length();

  void f() {
    g(\u0022""\u000aa""", 1);
  }
}
