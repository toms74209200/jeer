class A {
  void f() {
    y = A<B>.C::m;
    y = a.B<C>.D<E>::<T>m;
    y = A<B>.C<D>.E.F::m;
    y = A<B>.C[]::new;
    y = A<B>.C<D>[][]::new;
    y = A<B>.C::m.f();
    y = A<B>.C<@X D>::m[0];
    y = A<B>.C<D>.E<F>::m;
    y = a.B<C>.D.E<F>::m;
    y =
        someVeryLongQualifiedPackage.AnotherLongTypeName<FirstTypeArgument>.InnerTypeName<
                    SecondTypeArgument>
                .Deeper
            ::someMethod;
    y =
        SomeLongTypeNameHere<FirstVeryLongTypeArgument>.InnerTypeName<
                    SecondVeryLongTypeArgument, ThirdArgument>
                [][]
            ::new;
  }
}
