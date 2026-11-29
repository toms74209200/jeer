class A {
  void f() {
    try (final a<b> /* a comment
        spanning a line */ @A /* another
        comment */ x = null) {}
  }
}
