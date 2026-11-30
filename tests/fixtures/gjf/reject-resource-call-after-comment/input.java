class A {
  void f() {
    try (f /* a comment
        spanning a line */ ()) {}
  }
}
