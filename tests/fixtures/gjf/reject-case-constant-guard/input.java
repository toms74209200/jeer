class A {
  int g(Object o) {
    return switch (o) {
      case 1 when b -> 1;
      default -> 0;
    };
  }
}
