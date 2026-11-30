class A {
  void f() {
    try (var /* a comment
        spanning a line */ x[] = null) {}
  }
}
