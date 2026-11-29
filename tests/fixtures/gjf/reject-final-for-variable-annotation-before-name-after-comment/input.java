class A {
  void f() {
    for (final a /* a comment
        spanning a line */ @A /* another
        comment */ x : y) {}
  }
}
