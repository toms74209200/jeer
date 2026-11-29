class A {
  void f() {
    try {} catch (a /* a comment
        spanning a line */ @A /* another
        comment */ e) {}
  }
}
