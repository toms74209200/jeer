class A {
  void name() {
    try (B // d
        c =
        dddddddddddddddddddddddddddddddddddddddd(
            eeeeeeeeeeeeeeeeeeeeeeeeeeeeee, ffffffffffffffffffffffffffffff)) {}
  }

  void primitive() {
    try (int // d
        c =
        dddddddddddddddddddddddddddddddddddddddd(
            eeeeeeeeeeeeeeeeeeeeeeeeeeeeee, ffffffffffffffffffffffffffffff)) {}
  }

  void qualified() {
    try (final a.b.C<D> // d
        c =
        dddddddddddddddddddddddddddddddddddddddd(
            eeeeeeeeeeeeeeeeeeeeeeeeeeeeee, ffffffffffffffffffffffffffffff)) {}
  }

  void several() {
    try (@X
            B // d
                c =
                dddddddddddddddddddddddddddddddddddddddd(
                    eeeeeeeeeeeeeeeeeeeeeeeeeeeeee, ffffffffffffffffffffffffffffff);
        D // e
            e =
            dddddddddddddddddddddddddddddddddddddddd(
                eeeeeeeeeeeeeeeeeeeeeeeeeeeeee, ffffffffffffffffffffffffffffff)) {}
  }

  void inferred() {
    try (var // d
        c =
        dddddddddddddddddddddddddddddddddddddddd(
            eeeeeeeeeeeeeeeeeeeeeeeeeeeeee, ffffffffffffffffffffffffffffff)) {}
  }

  void fits() {
    try (B // d
        c = e) {}
  }

  void local() {
    B // d
        c =
            dddddddddddddddddddddddddddddddddddddddd(
                eeeeeeeeeeeeeeeeeeeeeeeeeeeeee, ffffffffffffffffffffffffffffff);
  }

  void loop() {
    for (B // d
        c :
            dddddddddddddddddddddddddddddddddddddddd(
                eeeeeeeeeeeeeeeeeeeeeeeeeeeeee, ffffffffffffffffffffffffffffff)) {}
  }
}
