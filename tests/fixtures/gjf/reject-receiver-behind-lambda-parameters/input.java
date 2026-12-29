class A {
  void f(@X(() -> 1) A this) { }
  void g(@X((int a) -> 1)
      A this) { }
}
