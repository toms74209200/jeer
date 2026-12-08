class A {
  void f() {
    String.format(
        """
        \45d aaaaaaaaaaaaaaaaaaaaaaaaaaaa\
        """,
        aaaaaaaaaaaaaaa, bbbbbbbbbbbbbbbbbbbb, cccccccccccccccc, d);
    String.format(
        "aaaa "
            + """
            \45d aaaaaaaaaaaaaa\
            """,
        aaaaaaaaaaaaaaa, bbbbbbbbbbbbbbbbbbbb, cccccccccccccccc, d);
  }

  enum E {
    F(
        """
        \45d aaaaaaaaaaaaaaaaaaaaaaaaaaaa\
        """,
        aaaaaaaaaaaaaaa, bbbbbbbbbbbbbbbbbbbb, cccccccccccccccc, d),
    G(
        "aaaa "
            + """
            \45d aaaaaaaaaaaaaa\
            """,
        aaaaaaaaaaaaaaa, bbbbbbbbbbbbbbbbbbbb, cccccccccccccccc, d);
  }
}
