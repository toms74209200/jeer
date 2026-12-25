class A {
  void type() {
    try (B[] // d
        c =
        dddddddddddddddddddddddddddddddddddddddd(
            eeeeeeeeeeeeeeeeeeeeeeeeeeeeee, ffffffffffffffffffffffffffffff)) {}
  }

  void annotated() {
    try (B @X [] // d
        c =
        dddddddddddddddddddddddddddddddddddddddd(
            eeeeeeeeeeeeeeeeeeeeeeeeeeeeee, ffffffffffffffffffffffffffffff)) {}
  }

  void name() {
    try (B // d
        c[] =
        dddddddddddddddddddddddddddddddddddddddd(
            eeeeeeeeeeeeeeeeeeeeeeeeeeeeee, ffffffffffffffffffffffffffffff)) {}
  }

  void both() {
    try (B[] // d
        c[] =
        dddddddddddddddddddddddddddddddddddddddd(
            eeeeeeeeeeeeeeeeeeeeeeeeeeeeee, ffffffffffffffffffffffffffffff)) {}
  }
}
