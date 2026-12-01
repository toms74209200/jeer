class A {
  void f() {
    x = a.<T> /* a comment
spanning a line */ new B();
  }
}
