class A {
  void f(int x) {
    switch (x) {
      default /* a comment
          spanning a line */ when b -> {}
    }
  }
}
