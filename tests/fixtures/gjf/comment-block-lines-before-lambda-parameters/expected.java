class A {
  void f() {
    f(
        /* a
        b */ (x, y) -> {
          g();
        });
  }
}
