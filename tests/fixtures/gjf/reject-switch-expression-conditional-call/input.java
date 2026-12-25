class A {
  void f() {
    x = b ? switch (a) { default -> 1; }.g() : c;
  }
}
