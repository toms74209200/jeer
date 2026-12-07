class A {
  boolean f(Object o) {
    return o  instanceof  void || o  instanceof  A<B>.C || o instanceof A.B<C>.D[];
  }
}
