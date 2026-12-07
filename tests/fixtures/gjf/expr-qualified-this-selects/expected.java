class A {
  class B {
    void f() {
      x = A.this;
      x = A.this.b;
      A.this.f(x);
      x = a.A.this.<T>f();
      x = A.this.f(y).g(z)[0];
      x = A.this.b[0];
      y = A.this::m;
      x =
          A.this
              .someVeryLongMethodName(firstArgument)
              .anotherVeryLongMethodName(secondArgument)
              .third();
    }
  }
}
