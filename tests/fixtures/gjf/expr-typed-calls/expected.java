class A {
  void f() {
    f(a, b);
    x = g();
    a.b.f(x);
    x = this.f(x)[0];
    x = a.f(x).g(y).z;
    x = a[0].f(1);
    run(x -> {
      return x;
    });
    foo.bar(
        x -> doSomethingWithAVeryLongMethodName(x, anotherArgumentThatIsLong, yetAnotherArgument));
    logger.atInfo().log("x %s", y);
    x = String.format("%s and %s", first, second);
    put(
        1, "one",
        22, "twenty-two");
    x =
        someVeryLongReceiverName
            .someVeryLongMethodName(firstArgument)
            .anotherVeryLongMethodName(secondArgument)
            .last();
    x =
        String.format(
            "%s and %s %s",
            firstVeryLongArgumentName, secondVeryLongArgumentName, thirdVeryLongArgumentName);
    logger.atInfo().withCause(someVeryLongCauseName).atMostEvery(10, SECONDS).log(
        "message %s", someVeryLongArgument);
    x = foo(y).bar();
    x = foo(y).bar().baz();
    x = a.f(x).<T>g(y);
    x =
        o.new I() {
          enum E {
            X(1)
          }
        };
    x =
        list.stream()
            .map(y -> y + 1)
            .filter(y -> y > someVeryLongThresholdValueName)
            .collect(Collectors.toList());
  }
}
