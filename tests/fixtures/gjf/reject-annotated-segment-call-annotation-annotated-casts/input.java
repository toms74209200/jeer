class A {
  void f() {
    a.@A({(@B A) x, (@B @C A) x, (@B(1) A) x, (@B int) x, (@B int[]) x, (@B x.Y) x, (@B List<T>) x}) b();
  }
}
