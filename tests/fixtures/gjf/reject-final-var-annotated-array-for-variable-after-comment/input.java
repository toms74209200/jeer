class A {
  void f() {
    for (final var /* a comment
        spanning a line */ @A [] /* another
        comment */ x : y) {}
  }
}
