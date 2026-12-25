class A {
  void f() {
    for (f(), switch (a) { default -> f(); }.g(); ; ) {}
  }
}
