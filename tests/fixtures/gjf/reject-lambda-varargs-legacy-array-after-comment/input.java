class A {
  void f() {
    g((int... a /* a comment
        spanning a line */ []) -> 1);
  }
}
