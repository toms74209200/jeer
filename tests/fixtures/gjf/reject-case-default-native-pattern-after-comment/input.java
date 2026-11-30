class A {
  void f(Object o) {
    switch (o) {
      case /* a comment
          spanning a line */ default native String s -> {}
    }
  }
}
