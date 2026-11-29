class A {
  void f() {
    try (final a /* a comment
        spanning a line */ @A /* another
        comment */ x = null) {}
  }
}
