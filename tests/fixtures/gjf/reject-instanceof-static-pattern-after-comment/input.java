class A {
  void f() {
    if (o instanceof static /* a comment
        spanning a line */ String s) {}
  }
}
