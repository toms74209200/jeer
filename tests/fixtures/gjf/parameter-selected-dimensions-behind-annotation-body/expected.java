class A {
  void f(
      int.@X(
              new B() {
                int d;
              })
          x[]
          c,
      C[].@X(
                  new B() {
                    int d;
                  })
              x
              .y[]
          d) {}

  void g(
      C
                  @X(
                      new B() {
                        int d;
                      })
                  []
              .x[]...
          c) {}

  void h(
      int.@X(
                  new B() {
                    int d;
                  })
              x[]
          this,
      int.@X(
                  new B() {
                    int d;
                  })
              x<
              B>[]
          c) {}

  A(
      C[].x[] // c
              @Z ...
          p) {}

  record R(
      C[] // c
              .x[]
          c,
      int d) {}
}
