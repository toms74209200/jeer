class A {
  void f() {
    y = a::m.f();
    y = this::m[0];
    y = (a)::m.f().g;
    y = f()::m.x;
    y = a::m.f()::n.g();
    y = new B()::m.f();
    y = super::m.f();
    y = a.b[0]::m.f();
    y =
        someVeryLongQualifierName.anotherLongFieldName::methodName
            .firstCall()
            .secondCall()
            .thirdCall();
  }
}
