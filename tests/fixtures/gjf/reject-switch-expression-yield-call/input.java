class A {
  void f() {
    x = switch (a) { default -> { yield switch (a) { default -> 1; }.g(); } };
  }
}
