class A {
  void f() {
    x = int.class;
    x = void.class;
    x = int[][].class;
    x = int.class.getName();
    y = void.class.f().g;
    x = int[].class.cast(z)[0];
    x = long.class[0];
    y = int[]::new;
    y = int @A []::new;
    y = boolean.class::cast;
    y = int[].class::cast;
    x = int.class.new B();
    x =
        double[][]
            .class
            .getComponentType()
            .getComponentType()
            .getSimpleName()
            .toLowerCase()
            .trim()
            .strip();
    y =
        void
            .class
            .getComponentTypeOfTheVoidClass()
            .getAnotherLongMethodName()
            .getYetAnotherOne(argument);
  }
}
