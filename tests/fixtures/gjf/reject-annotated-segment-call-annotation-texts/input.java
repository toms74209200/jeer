class A {
  void f() {
    a.@A({true, false, null, 'a', '\'', '\s', 'é', "x\ty\n\r\b\f", "\"\\\0\177~ ", "\u00e9😀"}) b();
  }
}
