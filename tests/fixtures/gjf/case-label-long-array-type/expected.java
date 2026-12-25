class A {
  void f() {
    switch (a) {
      case final Map<
                      KKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKK,
                      VVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVV>
                  []
              c ->
          g();
      case final Map<
                      KKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKK,
                      VVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVV>
                  [][]
              c ->
          g();
      case final Map<
                      KKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKK,
                      VVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVV>
                  @X []
              c
          when c.d() ->
          g();
      case int // d
                  []
              c ->
          g();
      case final Map<
                  KKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKK,
                  VVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVV>
              c ->
          g();
      case final B<C>[] c -> g();
    }
    switch (a) {
      case @X
          Map<KKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKK, VVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVV>[]
              _:
        g();
    }
    int b =
        switch (a) {
          case final Map<
                          KKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKK,
                          VVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVV>
                      []
                  c ->
              1;
          default -> 2;
        };
  }
}
