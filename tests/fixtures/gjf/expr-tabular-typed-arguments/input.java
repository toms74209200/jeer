class T {
  void m() {
    f(
        new int[] {}, a,
        new int[] {}, b);
    f(
        new int[] {1}, a,
        new int[] {2}, b);
    f(
        new int[][] {{}, {}}, a,
        new int[][] {{}, {}}, b);
    f(
        -1, a++,
        2, -b);
    f(
        1L, a,
        2, b);
    f(
        1.0f, 'a',
        2.0, "b");
    f(
        true, null,
        false, null);
    f(
        a + b, c,
        a - b, d);
    f(
        a + b, c,
        c + d, d);
    f(
        a.b, c.d(),
        e.f, g.h());
    f(
        a[0], b::c,
        d[1], e::f);
    f(
        this, A.this,
        super.x, B.class);
    f(
        new B(), (a),
        new C(), (b));
    f(
        (int) a, x -> x,
        (long) b, y -> y);
    f(
        a ? b : c, d = e,
        f ? g : h, i += j);
    f(
        a instanceof B, switch (a) { default -> 1; },
        c instanceof D, switch (b) { default -> 2; });
    f(
        int.class, A[].class,
        void.class, B.class);
    f(
        /* c */ a, b,
        /* d */ c, d);
    f(
        g()[0], a,
        h()[1], b);
    f(
        g().super(), a,
        h().super(), b);
    f(
        g().new B(), a,
        h().new C(), b);
    f(
        super(x), a,
        super(y), b);
    f(
        - -a, -b++,
        - -c, -d++);
    f(
        // c
        a, b,
        c, d);
    f(
        1, 2,
       3, 4);
    f(
        1, 2,
        3, 4, 5, 6);
    f(
        1, 2,
        3,
        4, 5, 6);
  }
  int[] a = {
    -x, 2,
    -y, 4,
  };
  int[] b = {
    x++, 2,
    y++, 4,
  };
}
