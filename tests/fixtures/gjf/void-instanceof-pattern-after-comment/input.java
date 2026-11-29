class A {
  void f() {
    b = x instanceof /* a comment
        spanning a line */ void /* another
        comment */ v;
  }
}
