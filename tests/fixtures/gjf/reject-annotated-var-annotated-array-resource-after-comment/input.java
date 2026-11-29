class A {
  void f() {
    try (@A var /* a comment
        spanning a line */ @B [] /* another
        comment */ x = null) {}
  }
}
