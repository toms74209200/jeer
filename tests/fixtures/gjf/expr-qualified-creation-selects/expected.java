class A {
  void f() {
    x = f().new B().g();
    x = (a).new B() {}.c;
    x = a.new B();
    x = a.b.new <T>B(y).c[0];
    x =
        this.new B() {
          <T> @Q void m() {}
        };
    x = f().new B()[0];
    x = a.new B().new C(y);
    x =
        outerObjectName.new InnerClassName(argumentOne, argumentTwo)
            .methodName(argumentThree)
            .otherMethod();
    x =
        outerObjectName.someField
        .new InnerClassName(argumentOne, argumentTwo, argumentThree, argumentFour);
    x =
        super.f().new B() {
          int c;
        }.d(e);
  }
}
