class A {
  void f() {
    @A var /* a comment
        spanning a line */ @B [] /* another
        comment */ x = null;
  }
}
