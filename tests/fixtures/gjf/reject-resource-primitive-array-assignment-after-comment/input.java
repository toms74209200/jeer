class A {
  void f() {
    try (int /* a comment
        spanning a line */ [] /* a comment
        spanning a line */ = x) {}
  }
}
