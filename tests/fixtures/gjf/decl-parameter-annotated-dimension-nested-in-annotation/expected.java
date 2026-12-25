class A {
  void f(
      int
          a
              @X(
                  b =
                      new A() {
                        void f(int a @X []) {}
                      })
              []) {}
}
