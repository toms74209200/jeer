class A {
  void g(Object o) {
    switch (o) {
      case String s when a[(b) /* a comment
          spanning a line */ -> c] -> {}
      default -> {}
    }
  }
}
