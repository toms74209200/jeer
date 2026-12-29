class A {
  void f(@X((int a) -> 1) A b.c, int d) {}

  A(
      @X(
              new B() {
                void g(A this) {}
              })
          A b.c.d) {}
}
