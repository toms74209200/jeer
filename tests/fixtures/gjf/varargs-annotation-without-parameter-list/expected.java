class A {
  void f(int @X(() -> 1) ... c) {}

  void g(
      List<String> @X((a, d) -> 1)
              @Y(
                  new B() {
                    void g() {}
                  })
              ...
          c) {}

  void h(@X((int a) -> 1) String @Y ... c) {}

  void i(int @X((int a) -> 1) []... c) {}

  void j(List<@X((int a) -> 1) String>... c) {}
}
