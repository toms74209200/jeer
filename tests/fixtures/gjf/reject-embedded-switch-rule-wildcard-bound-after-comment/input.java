class A {
  void f() {
    switch (x) { case 1 -> a<? extends /* a comment
    spanning a line */ _> y; }
  }
}
