class A {
  void f() {
    x = f().<T> /* a comment
spanning a line */ super.g();
  }
}
