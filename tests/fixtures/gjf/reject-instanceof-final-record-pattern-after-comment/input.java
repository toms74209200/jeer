class A {
  void f() {
    if (o instanceof final /* a comment
        spanning a line */ R(int x)) {}
  }
}
