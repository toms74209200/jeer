class A {
  void f() {
    x =
        a
            instanceof
            B<T>[]::m
                + f(
                    "word word word word word word word word word word word word word word word"
                        + " word word word word word word word word word word word word word word"
                        + " word end");
    x =
        a
            instanceof
            B<T>[]::m
                + "a"
                + f(
                    "word word word word word word word word word word word word word word word"
                        + " word word word word word word word word word word word word word word"
                        + " word end")
                + "b";
  }
}
