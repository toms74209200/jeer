class A {
  void f() {
    try (@A a<b> /* a comment
        spanning a line */ @B /* another
        comment */ x = null) {}
  }
}
