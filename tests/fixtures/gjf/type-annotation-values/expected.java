class A {
  void f(
      List<@A String> a,
      List<@A(/* c */ ) String> n,
      List<@A(1) String> b,
      List<@A(@B) String> c,
      List<@A({}) String> d,
      List<@A({,}) String> e,
      List<
              @A({
                1, 2,
              })
              String>
          f,
      List<
              @A(
                  x = 1,
                  y = {2, 3})
              String>
          g,
      List<@A(x = 1, y = 2) String> h,
      List<@A(x = new int[1]) String> i,
      List<@A(new Object()) String> j,
      List<@A(x ? 1 : 2) String> k,
      List<@A(new int[] {1}[0]) String> l,
      List<@A(1, 2) String> m) {
    if (o instanceof final @A(1) @B(x = {2}) String s) {}
  }
}
