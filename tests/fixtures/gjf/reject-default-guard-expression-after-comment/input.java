class A {
  int f(Object o) {
    return switch (o) {
      default /* a comment
          spanning a line */ when b -> 2;
    };
  }
}
