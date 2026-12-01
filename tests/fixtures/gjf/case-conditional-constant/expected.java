class A {
  int g(int o) {
    return switch (o) {
      case a ? b : c -> 1;
      default -> 0;
    };
  }
}
