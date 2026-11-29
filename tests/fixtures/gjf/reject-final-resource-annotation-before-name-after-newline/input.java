class A {
  void f() {
    try (final a
        @A
        x = null) {}
  }
}
