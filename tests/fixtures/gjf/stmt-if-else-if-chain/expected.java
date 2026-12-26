class A {
  void f() {
    if (a) {
      b();
    } else if (c) {
      d();
    } else if (e) {
      g();
    }
    if (a) b();
    else if (c) d();
    else if (e) g();
    else h();
  }
}
