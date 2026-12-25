class A {
  void f() {
    f(
        (/* a
       b */ x, // c
            y) -> {
          g();
        });
  }
}
