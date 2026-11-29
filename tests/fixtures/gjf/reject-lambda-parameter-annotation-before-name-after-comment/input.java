class A {
  void f() {
    g((a /* a comment
        spanning a line */ @A /* another
        comment */ x) -> 1);
  }
}
