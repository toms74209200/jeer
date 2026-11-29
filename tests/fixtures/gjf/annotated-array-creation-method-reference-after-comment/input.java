class A {
  void f() {
    x = /* a comment
        spanning a line */ @A /* another
        comment */ new B[0]::m;
  }
}
