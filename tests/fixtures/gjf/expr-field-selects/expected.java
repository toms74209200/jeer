class A {
  void f() {
    x = a.b;
    x = a.b.c[0];
    x = this.y;
    x = this.a.b[0][1];
    x = a[0].b;
    x = a.b[0].c[1];
    a.b = c.d;
    x = this.a::m;
    x = someVeryLongReceiverName.someVeryLongFieldName.anotherVeryLongFieldName.yetAnotherLongField;
    x =
        this.someVeryLongFieldName[someVeryLongIndexExpression]
            .anotherVeryLongFieldName[yetAnotherIndex];
  }
}
