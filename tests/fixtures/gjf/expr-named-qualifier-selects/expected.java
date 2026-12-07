class A {
  void f() {
    y = a.b::m;
    y = a.b.C::<T>m;
    y = A[]::new;
    y = a.B[][]::new;
    y = a.B @X []::new;
    x = A[].class;
    x = a.B[].class.getName();
    x = A[][].class.cast(z)[0];
    y = A[].class::cast;
    x = A[].class.new B();
    y = a.b::m.f();
    x =
        someVeryLongPackageName.SomeVeryLongClassName[]
            .class
            .getComponentType()
            .getSimpleName()
            .toLowerCase()
            .trim();
    y =
        someVeryLongPackageName
                    .anotherVeryLongPackageName
                    .yetAnotherPackageName
                    .SomeVeryLongClassName
                []
            ::new;
    y =
        someVeryLongQualifierName
                .anotherLongFieldName
                .yetAnotherFieldName
                .andOneMoreFieldName
                .andTheLast
            ::methodName;
  }
}
