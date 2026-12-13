class A {
  void f() {
    x =
        a
            instanceof
            B<T>[]::m
                + "A literal after a method reference pattern that passes the limit of the line by"
                + " far";
    x =
        a
            instanceof
            B<T>[]::m * c
                + "A literal after a product of a method reference that passes the limit of the"
                + " line by far";
    x =
        a
            instanceof
            B<T>[]::m
                == f(
                    "A literal in an argument compared with a method reference pattern that passes"
                        + " the limit");
  }
}
