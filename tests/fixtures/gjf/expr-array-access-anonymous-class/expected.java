class A {
  void f() {
    x = new B() {}[0];
    x =
        new B() {
              int y;
            }
            [someVeryLongIndexExpressionNameHere + anotherVeryLongIndexOne];
  }
}
