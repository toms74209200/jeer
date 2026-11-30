class A {
  void f(Object o) {
    switch (o) {
      case R(final /* a comment
          spanning a line */ Q(int y)) -> {}
    }
  }
}
