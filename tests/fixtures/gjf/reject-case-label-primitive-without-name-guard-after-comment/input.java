class A {
  void f(Object o) {
    switch (o) {
      case R(int /* a comment
spanning a line */ ) when x -> {}
      default -> {}
    }
  }
}
