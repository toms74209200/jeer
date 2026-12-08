class A {
  void f() {
    a.@A({x(y = 1), x(y += 1), x(y = z = 1), x(y += z = 1), x(y = z += 1), x(y ? z = 1 : w), x(y >>>= 1), y[z = 1], (y = 1)}) b();
  }
}
