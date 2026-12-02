class A {
  int f(Object o) {
    return switch (o) {
      default
          when b -> 2;
    };
  }
}
