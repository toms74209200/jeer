class A {
  void f() {
    Object r = x -> {}.toString();
    r = x -> {}[0];
    r = x -> {}::m;
    r = (int x) -> {}.toString();
  }
}
