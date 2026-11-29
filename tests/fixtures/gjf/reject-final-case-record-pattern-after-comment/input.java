class A {
  void f(Object o) {
    switch (o) {
      case final /* a comment
          spanning a line */ R(int x) -> {}
    }
  }
}
