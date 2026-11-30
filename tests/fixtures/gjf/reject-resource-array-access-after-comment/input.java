class A {
  void f() {
    try (a /* a comment
        spanning a line */ [0]) {}
  }
}
