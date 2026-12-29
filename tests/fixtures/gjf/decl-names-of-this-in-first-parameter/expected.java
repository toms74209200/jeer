class A {
  void f(
      @X(
              new B() {
                int this = 1, a;

                <T> void this() {
                  this.this();
                }

                class this<this> {}
              })
          int c) {}

  void g(
      @X(
              () -> {
                final A this = a::this;
                try {
                } catch (E this) {
                }
              })
          A this,
      int d) {}

  A(@a.this A.this c) {}

  void h(@X(new a.this(a instanceof B(C this))) A.this b.this) {}
}
