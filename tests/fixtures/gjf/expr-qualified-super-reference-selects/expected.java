class A extends C {
  class B {
    void f() {
      y = A.super::m.f();
      y = a.A.super::m[0];
      y = A.super::m::n;
    }
  }
}
