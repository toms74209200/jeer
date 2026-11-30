class A {
  void f(Object o) {
    switch (o) {
      case R(static /* a comment
          spanning a line */ int x) -> {}
    }
  }
}
