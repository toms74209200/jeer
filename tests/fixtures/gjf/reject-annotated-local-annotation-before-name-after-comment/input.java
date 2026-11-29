class A {
  void f() {
    @A a /* a comment
        spanning a line */ @B /* another
        comment */ x;
  }
}
