class A {
  void f() {
    @A a<b>[] /* a comment
        spanning a line */ @B /* another
        comment */ x;
  }
}
