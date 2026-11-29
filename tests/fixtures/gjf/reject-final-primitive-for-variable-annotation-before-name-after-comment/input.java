class A {
  void f() {
    for (final int /* a comment
        spanning a line */ @A /* another
        comment */ x : y) {}
  }
}
