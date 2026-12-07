class A {
  void f() {
    x = f().new B();
    x = (a).new B();
    x = super.f().new B();
  }
}
