class A {
  void f() {
    for (switch (a) { default -> f(); }[0]++; ; ) {}
  }
}
