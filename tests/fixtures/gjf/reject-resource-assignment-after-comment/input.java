class A {
  void f() {
    try (x /* a comment
        spanning a line */ = y) {}
  }
}
