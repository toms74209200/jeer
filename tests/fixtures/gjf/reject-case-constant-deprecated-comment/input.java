class A {
  int f(int a) {
    return switch (a) {
      case /** a @deprecated */ 1 -> 1;
      case
          /**
           * a
           *
           * @deprecated b
           */
          2 ->
          2;
      default -> 3;
    };
  }
}
