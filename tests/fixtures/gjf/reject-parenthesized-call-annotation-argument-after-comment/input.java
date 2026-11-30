class A {
  void f() {
    x = (f( /* a comment
        spanning a line */ @A)) - 1;
  }
}
