enum E {
  A(1, g(2)),
  B(),
  C(x -> {}) {},
  D(x -> x) {},
  F(
      x -> {
        f();
      }) {}
}

class T {
  void m() {
    x = new B(a, f(x), "s" + 1);
    y = new B(() -> {}) {};
    z = a.new B(x, y);
    w = f().new B(x -> {});
    v =
        new B(x -> {
          f();
        });
    u = new <T>B(c) {};
    t =
        new B(
            x -> {
              f();
            }) {};
    s =
        a
        .new B(
            x -> {
              f();
            }) {};
  }
}
