class A {
  void f() {
    try (final var
        @A []
        x = null) {}
  }
}
