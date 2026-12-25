class A {
  int f(int a) {
    return switch (a) {
      case 1 -> g()
      // c
      ;
      default -> 2
      // d
      ;
    };
  }
}
