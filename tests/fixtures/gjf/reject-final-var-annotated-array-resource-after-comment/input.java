class A {
  void f() {
    try (final var /* a comment
        spanning a line */ @A [] /* another
        comment */ x = null) {}
  }
}
