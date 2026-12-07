class A {
  class B extends C {
    B(D d) {
      f().super();
    }

    B(D d, int x) {
      this.super(x);
    }

    B(D d, long x) {
      (d).super(x, 1);
    }

    B(D d, char x) {
      a.b().super(x);
    }

    B(D d, byte x) {
      new D().super();
    }

    B(D d, short x) {
      a[0].super();
    }

    B(D d, float x) {
      x = f().super().g(y)[0];
    }

    B(D someVeryLongOuterInstanceName, double x) {
      someVeryLongOuterInstanceName
          .getOuterInstance(firstArgumentName)
          .super(secondArgumentName, thirdArgumentName);
    }
  }
}
