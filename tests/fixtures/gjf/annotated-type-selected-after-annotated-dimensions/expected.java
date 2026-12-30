class A {
  Object a = (@X C @Y [].x) c;
  Object b =
      (@X(
                  new B() {
                    int d;
                  })
              C @Y []
              .x)
          c;
  Object c =
      (D
              & @X(
                      new B() {
                        int d;
                      })
                  int @Y [][]
                  .x)
          c;
  Object d = (b.@X C[].x) c;
  B<
          ? extends
              @X(
                      new B() {
                        int d;
                      })
                  C @Y []
                  .x>
      e;
}
