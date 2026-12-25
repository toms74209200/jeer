class A {
  void f() {
    switch (a) {
      case R(
              final Map<
                          KKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKK,
                          VVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVV>
                      []
                  c) ->
          g();
      case R(
              S(
                  final Map<
                              KKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKK,
                              VVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVV>
                          [][]
                      c),
              B d) ->
          g();
      case R(
              final B d,
              @X
                  Map<
                              KKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKK,
                              VVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVV>
                          @Y []
                      _) ->
          g();
      case R(
              B // e
                      []
                  c,
              _) ->
          g();
      case R(
              final Map<
                      KKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKK,
                      VVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVV>
                  c) ->
          g();
      case R(final B<C>[] c) -> g();
    }
    b =
        a
            instanceof
            R(
                final Map<
                            KKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKK,
                            VVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVV>
                        []
                    c);
  }
}
