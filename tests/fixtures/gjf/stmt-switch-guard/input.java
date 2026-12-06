class A {
  void f(Object o) {
    switch (o) {
      case R r   when   r.x() > 0 -> g();
      default -> {}
    }
  }
}
