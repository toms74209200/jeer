class A {
  void f() {
    try (a<b>[] /* a comment
        spanning a line */ @A /* another
        comment */ x = null) {}
  }
}
