class A {
  boolean b = o instanceof R(A @X((int a) -> 1) [] c, @X(a -> 1) A d, A @X(f(a -> 1)) [] e);
  boolean g =
      o
          instanceof
          R(
              A<B @X(a -> 1) []> c,
              A
                      @X(
                          () -> {
                            x = a -> 1;
                          })
                      []
                  d);
  boolean h =
      o
          instanceof
          R(
              A
                      @X(
                          new B(a -> 1) {
                            Object p = a -> 1;
                          })
                      []
                  c);
  boolean i = o instanceof R(A @X(<D>this() | a -> 1) [] c, A @X(f().<D>g(), a -> 1) [] d);
  boolean j = o instanceof final A @X(a -> 1) [] c;

  void f() {
    switch (o) {
      case A @X((B @Y(a -> 1) []) d) [] c when (B @X(a -> 1) []) c == B.<@X(a -> 1) D>f() -> {}
      case R(
              A
                      @X(
                          switch (a) {
                            default -> a -> 1;
                          })
                      []
                  c) -> {
        A @X(a -> 1) [] d;
      }
    }
  }
}
