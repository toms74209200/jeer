class A {
  void f() {
    List<? extends /* a comment
        spanning a line */ @A void /* another
        comment */ > l;
  }
}
