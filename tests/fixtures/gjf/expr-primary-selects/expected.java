class A {
  void f() {
    x = (a).f();
    x = (a).<T>f(x);
    x = (a).b;
    x = (a)[0].b;
    x = (a).b.c(y)[0];
    x = new B().f();
    x = new B(x) {}.f();
    x = "s".length();
    x = new int[0].length;
    new Thread(
            () -> {
              run();
            })
        .start();
    x =
        (someVeryLongReceiverName)
            .someVeryLongMethodName(firstArgument)
            .anotherVeryLongMethodName(secondArgument);
    x =
        new SomeVeryLongClassName(firstArgument)
            .someVeryLongMethodName(secondArgument)
            .anotherMethodName();
  }
}
