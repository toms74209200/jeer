class A {
  int f(int x) {
    return switch (x) {
      default -> {
        yield (x, y);
      }
    };
  }
}
