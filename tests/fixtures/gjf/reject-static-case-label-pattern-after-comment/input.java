class A {
  void f(Object o) {
    switch (o) {
      case static /* a comment
          spanning a line */ String s -> {}
    }
  }
}
