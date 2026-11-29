class A {
  void f() {
    for (@A a<b> /* a comment
        spanning a line */ @B /* another
        comment */ x : y) {}
  }
}
