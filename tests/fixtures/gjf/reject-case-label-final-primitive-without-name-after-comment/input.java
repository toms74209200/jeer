class A {
  void f(Object o) {
    switch (o) {
      case R(final int /* a comment
spanning a line */ ) -> {}
      default -> {}
    }
  }
}
