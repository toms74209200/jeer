class A {
  void f() {
    switch (x) { case 1 -> a < /* a comment
    spanning a line */ 1; }
  }
}
