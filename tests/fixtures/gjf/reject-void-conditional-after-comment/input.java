class A {
  void f() {
    x = a ? /* a comment
        spanning a line */ void /* another
        comment */ : b;
  }
}
