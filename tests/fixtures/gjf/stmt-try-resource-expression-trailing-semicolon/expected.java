class A {
  void f() {
    try (r;
        B b = c; ) {}
  }
}
