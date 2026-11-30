class A {
  void f() {
    r = (@A /* a comment
        spanning a line */ int) -> {};
  }
}
