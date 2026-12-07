class A extends B {
  A() {
    this(1);
  }

  A(int x) {
    super(x);
  }

  A(long x) {
    <T>this(1);
  }

  A(char c) {
    <T, U>super(c);
  }

  A(B o) {
    o.<T>super();
  }

  void f() {
    a.<T>f(x);
    x = this.<String, Integer>g();
    x = a.b.<T>f(x).g(y);
    x = a.<T>f(x).<U>g(y)[0];
    x =
        someVeryLongReceiverName
            .<SomeVeryLongTypeName>someVeryLongMethodName(firstArgument)
            .<OtherType>anotherVeryLongMethodName(secondArgument);
    x =
        someVeryLongReceiverName
            .<SomeVeryLongTypeName, AnotherVeryLongTypeName, YetAnotherVeryLongTypeName>
                someVeryLongMethodName(firstArgument);
  }
}
