class A {
  void f(Object o) {
    switch (o) {
      case final String /* a comment
spanning a line */ -> {}
      default -> {}
    }
  }
}
