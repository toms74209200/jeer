class A {
  void f() {
    return switch (a) { default -> 1; }.g();
  }
}
