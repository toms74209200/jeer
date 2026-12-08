class A {
  void f() {
    a.@A({x().new Y(), x().new <T>Y(1), x().new @B Y<T>(), x().new Y<>(), x().new Y().z, x.new Y()}) b();
  }
}
