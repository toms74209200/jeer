class A {
  void f() {
    g(a<b> /* a comment
        spanning a line */ @A /* another
        comment */ []::new);
  }
}
