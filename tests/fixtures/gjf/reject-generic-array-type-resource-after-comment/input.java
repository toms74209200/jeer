class A {
  void f() {
    try (a<b> /* a comment
        spanning a line */ [ /* another
        comment */ ] /* a third
        comment */ ) {}
  }
}
