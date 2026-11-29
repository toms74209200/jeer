class A {
  void f() {
    switch (x) { case 1 -> /* a comment
    spanning a line */ a<b> /* a comment
    spanning a line */ y; }
  }
}
