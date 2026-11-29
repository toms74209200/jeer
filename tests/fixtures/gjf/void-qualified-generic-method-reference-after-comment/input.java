class A {
  void f() {
    r = B<A>.C< /* a comment
        spanning a line */ void /* another
        comment */ >::m;
  }
}
