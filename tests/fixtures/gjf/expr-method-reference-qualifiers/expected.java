class A {
  void f() {
    x = this::h;
    x = super::i;
    x = (a)::m;
    x = "s"::length;
    x = List::<String, Integer>of;
    x = a.b.C::m;
    x = f()::g;
    x = a[0]::m;
    Function<String, Integer> fn =
        someVeryLongQualifierName.anotherLongFieldName.yetAnotherFieldName::method;
    Function<String, Integer> gn =
        this::<VeryLongTypeArgumentName, AnotherVeryLongTypeArgumentName>someMethod;
    x =
        (someVeryLongQualifierNameThatIsLong
                + anotherLongFieldNameThatIsAlsoLong
                + yetAnotherFieldName)
            ::methodName;
  }
}
