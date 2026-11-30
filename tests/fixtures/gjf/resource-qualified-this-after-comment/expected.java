class A {
  void f() {
    try (A /* a comment
           spanning a line */.this) {}
  }
}
