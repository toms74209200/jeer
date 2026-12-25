class A {
  void f() {
    f(switch (a) { default -> 1; }.g());
  }
}
