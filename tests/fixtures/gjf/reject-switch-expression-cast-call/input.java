class A {
  void f() {
    x = (A) switch (a) { default -> 1; }.g();
  }
}
