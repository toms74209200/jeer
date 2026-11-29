class A {
  int f(int a) {
    return switch (a) {
      case 1 /* the arrow
      is missing */ 0;
    };
  }
}
