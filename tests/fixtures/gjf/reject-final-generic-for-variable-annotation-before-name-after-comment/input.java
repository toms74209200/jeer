class A {
  void f() {
    for (final a<b> /* a comment
        spanning a line */ @A /* another
        comment */ x : y) {}
  }
}
