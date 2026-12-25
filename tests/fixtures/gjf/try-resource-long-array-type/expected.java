class A {
  void type() {
    try (Mmmmmmmmmmmmmmmmmmmmmmmmmmmmmmm<
                KKKKKKKKKKKKKKKKKKKKKKKKKKKKKK, VVVVVVVVVVVVVVVVVVVVVVVVVVVVVV>
            []
        c = d) {}
  }

  void annotated() {
    try (Mmmmmmmmmmmmmmmmmmmmmmmmmmmmmmm<
                KKKKKKKKKKKKKKKKKKKKKKKKKKKKKK, VVVVVVVVVVVVVVVVVVVVVVVVVVVVVV>
            @X []
        c = d) {}
  }

  void name() {
    try (Mmmmmmmmmmmmmmmmmmmmmmmmmmmmmmm<
                KKKKKKKKKKKKKKKKKKKKKKKKKKKKKK, VVVVVVVVVVVVVVVVVVVVVVVVVVVVVV>
        c[] = d) {}
  }

  void both() {
    try (Mmmmmmmmmmmmmmmmmmmmmmmmmmmmmmm<
                KKKKKKKKKKKKKKKKKKKKKKKKKKKKKK, VVVVVVVVVVVVVVVVVVVVVVVVVVVVVV>
            []
        c[] = d) {}
  }

  void none() {
    try (Mmmmmmmmmmmmmmmmmmmmmmmmmmmmmmm<
            KKKKKKKKKKKKKKKKKKKKKKKKKKKKKK, VVVVVVVVVVVVVVVVVVVVVVVVVVVVVV>
        c = d) {}
  }
}
