class A {
  void f(int b, List<String> @X(new B() { void g(int a) {} }) @Y ... c) {}
}
