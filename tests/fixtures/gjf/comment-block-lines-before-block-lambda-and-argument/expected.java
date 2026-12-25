class A {
  void f() {
    f(
        /* a
       b */ x -> {
          g();
        },
        y);
  }
}
