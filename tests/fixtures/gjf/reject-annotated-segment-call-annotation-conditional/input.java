class A {
  void f() {
    a.@A({x ? y : z, x ? y ? 1 : 2 : z ? 3 : 4, x || y ? 1 + 2 : -3}) b();
  }
}
