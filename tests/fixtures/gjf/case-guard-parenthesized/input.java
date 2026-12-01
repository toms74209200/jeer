class A {
  int g(Object o) {
    return switch (o) {
      case String s when (b) -> 1;
      default -> 0;
    };
  }
}
