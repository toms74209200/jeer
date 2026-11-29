class A {
  void f() {
    @A int /* a comment
        spanning a line */ @B /* another
        comment */ x;
  }
}
