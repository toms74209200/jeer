class A {
  void f(Object o) {
    switch (o) {
      case R(int a, int /* a comment
spanning a line */ ) -> {}
      default -> {}
    }
  }
}
