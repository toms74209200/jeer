class A {
  void f() {
    r = B< /* a comment
        spanning a line */ @A void /* another
        comment */ >::m;
  }
}
