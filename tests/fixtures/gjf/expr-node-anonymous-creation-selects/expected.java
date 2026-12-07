class A {
  void f() {
    x = new B(new C() {}.d());
    x = new B(a.new C() {}.d());
  }
}
