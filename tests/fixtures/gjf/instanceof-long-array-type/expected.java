class A {
  boolean f() {
    b =
        a
            instanceof
            Map<KKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKK, VVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVV>
                    []
                c;
    b =
        a
            instanceof
            final Map<
                        KKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKK,
                        VVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVV>
                    [][]
                c;
    b =
        a
            instanceof
            @X
                Map<
                            KKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKK,
                            VVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVV>
                        @Y []
                    _;
    b =
        a
            instanceof
            B // d
                    []
                c;
    b =
        a
            instanceof
            Map<KKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKK, VVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVV>
                c;
    b = a instanceof B<C>[] c;
    return !(a
            instanceof
            Map<KKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKK, VVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVV>
                    []
                c)
        || c.d();
  }
}
