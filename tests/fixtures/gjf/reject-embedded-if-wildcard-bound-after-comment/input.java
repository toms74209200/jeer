class A {
  void f() {
    if (x) a<? extends /* a comment
    spanning a line */ _> y;
  }
}
