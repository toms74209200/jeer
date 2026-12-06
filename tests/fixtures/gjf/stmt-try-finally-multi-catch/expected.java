class A {
  void f() {
    try {
      g();
    } finally {
      h();
    }
    try {
      g();
    } catch (A | B | C e) {
      h();
    }
  }
}
