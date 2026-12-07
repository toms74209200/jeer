class A extends C {
  class B {
    void f() {
      x = A.super.b;
      A.super.f(x);
      x = a.A.super.<T>f();
      x = A.super.f(y).g(z)[0];
      x = A.super.b[0];
      x = A.super.b.c;
      x =
          A.super
              .someVeryLongMethodName(firstArgument)
              .anotherVeryLongMethodName(secondArgument)
              .third();
    }
  }
}
