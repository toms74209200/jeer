class A {
  void f() {
    x = /* a comment
        spanning a line */ @A /* another
        comment */ "s".length()::m;
  }
}
