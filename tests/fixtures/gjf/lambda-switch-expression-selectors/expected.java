class A {
  void f() {
    h(
        () ->
                switch (a) {
                  default -> 1;
                }
            .g());
    h(
        () ->
                switch (a) {
                  default -> f();
                }
            .g());
    h(
        () ->
                switch (a) {
                  default -> 1;
                }
            [0]);
    h(
        () ->
            switch (a) {
              default -> 1;
            }++);
    h(
        () ->
                switch (a) {
                  default -> 1;
                }
            ::g);
    h(
        b ->
                switch (a) {
                  default -> 1;
                }
            .g());
    h(
        (b, c) ->
                switch (a) {
                  default -> 1;
                }
            .g++);
    x =
        () ->
                switch (a) {
                  default -> 1;
                }
            .g();
    x =
        b ->
            c ->
                switch (a) {
                  default -> 1;
                }
            .new B();
  }
}
