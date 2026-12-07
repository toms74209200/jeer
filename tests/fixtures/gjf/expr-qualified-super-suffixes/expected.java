class A extends C {
  class B extends D {
    B(E o) {
      o.super();
    }

    B(E o, int x) {
      o.e.super(x, 1);
    }

    void f() {
      y = A.super::m;
      y = a.A.super::<T>m;
      g(A.super::m);
      x = o.super(y).f();
      y =
          someVeryLongPackageName.anotherVeryLongPackageName.SomeVeryLongClassName.super
              ::someMethodName;
    }

    B(E someVeryLongOuterInstanceName, int x) {
      someVeryLongOuterInstanceName.anotherVeryLongFieldName.super(
          firstArgumentName, secondArgumentName);
    }
  }
}
