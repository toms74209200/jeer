class A {
  void f(Object o) {
    switch (o) {
      case public /* a comment
          spanning a line */ String s -> {}
    }
  }
}
