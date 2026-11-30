class A {
  void f() {
    try {
    } catch (A | /* a comment
        spanning a line */ void e) {
    }
  }
}
