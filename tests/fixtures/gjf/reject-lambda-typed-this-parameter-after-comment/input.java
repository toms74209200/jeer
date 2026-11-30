class A {
  void f() {
    g((A /* a comment
spanning a line */ this) -> 1);
  }
}
