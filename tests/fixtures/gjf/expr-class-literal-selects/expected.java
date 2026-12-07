class A {
  void f() {
    x = a.class;
    x = a.b.class;
    x = A.class.getName();
    y = a.b.C.class.cast(z).f().g;
    x = A.class[0];
    y = a.b.class::cast;
    x = a.class.new B();
    x =
        com.example.SomeVeryLongTypeName.class
            .getDeclaredMethod(firstArgument)
            .getAnnotation(secondArgument)
            .value();
  }
}
