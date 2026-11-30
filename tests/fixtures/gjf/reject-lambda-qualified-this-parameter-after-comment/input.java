class A {
  void f() {
    g((a.this /* a comment
spanning a line */ , b) -> 1);
  }
}
