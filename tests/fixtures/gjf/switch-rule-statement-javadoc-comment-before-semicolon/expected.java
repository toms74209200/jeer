class A {
  void f(int a) {
    switch (a) {
      case 1 ->
          g()
          /** c */
          ;
      default ->
          new B()
          /** d */
          ;
    }
  }
}
