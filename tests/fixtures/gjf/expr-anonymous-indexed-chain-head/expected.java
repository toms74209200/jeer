class A {
  void f() {
    x = a.new B() {}[0];
    x = new B() {}[0].y;
    x = a.new B() {}[0].y();
    x =
        new B() {
              int size() {
                return 1;
              }
            }
            [index].toString()
            .trim()
            .length()
            .someVeryLongMethodName();
    x =
        outer.new B() {
              int size() {
                return 1;
              }
            }
            [index].toString()
            .trim()
            .length()
            .someLongMethod();
  }
}
