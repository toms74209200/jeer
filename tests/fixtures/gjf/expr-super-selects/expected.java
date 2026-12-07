class A extends B {
  void f() {
    x = super.f;
    super.f(x);
    x = super.<T>f();
    x = super.f(y).g(z)[0];
    x = super.f[0];
    x = super.f.g;
    x =
        super.someVeryLongMethodName(firstArgument)
            .anotherVeryLongMethodName(secondArgument)
            .third();
  }
}
