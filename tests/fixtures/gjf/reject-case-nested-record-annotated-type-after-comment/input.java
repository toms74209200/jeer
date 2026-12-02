class A {
  void f(Object o) {
    switch (o) {
      case R(B.@A C /* a comment
          spanning a line */ .@D E()) -> {}
      default -> {}
    }
  }
}
