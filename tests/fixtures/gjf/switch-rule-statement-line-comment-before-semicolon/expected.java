class A {
  void f(int a) {
    switch (a) {
      case 1 ->
          g()
          // c
          ;
      default ->
          a = 2
          // d
          ;
    }
  }
}
