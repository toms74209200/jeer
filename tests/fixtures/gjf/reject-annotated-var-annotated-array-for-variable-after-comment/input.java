class A {
  void f() {
    for (@A var /* a comment
        spanning a line */ @B [] /* another
        comment */ x : y) {}
  }
}
