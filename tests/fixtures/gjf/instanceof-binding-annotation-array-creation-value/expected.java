class A {
  void f(Object o) {
    if (o
        instanceof
        @Values(
                value = new int
                    [aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa])
            String s) {}
    if (o
        instanceof
        R(
            @Values(
                    value = new int
                        [aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa])
                String s)) {}
    switch (o) {
      case @Values(
                  value = new int
                      [aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa])
              String s -> {}
      case R(
              @Values(
                      value = new int
                          [aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa])
                  String s) -> {}
      default -> {}
    }
  }
}
