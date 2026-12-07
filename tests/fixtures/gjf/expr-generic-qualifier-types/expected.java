class A {
  void f() {
    y = a.b.C<D>::m;
    y = A<?>::m;
    y = A<? extends B>::m;
    y = a.B<C>[][]::new;
    y = A<B, C>::m;
    y = A<@X B>::m;
    y = A<int[]>::m;
    y =
        someVeryLongQualifiedPackage.anotherLongName.YetAnotherLongTypeName<
                FirstTypeArgument, SecondTypeArgument>
            ::someMethod;
    y =
        SomeLongTypeNameHere<FirstVeryLongTypeArgument, SecondVeryLongTypeArgument, ThirdArgument>[]
                []
            ::new;
    y =
        A<SomeVeryLongTypeArgumentName, AnotherVeryLongTypeArgumentName, YetAnotherVeryLongTypeName>
            ::m;
  }
}
