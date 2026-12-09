class T {
  Object o =
      new @B(
          f(() -> {
            g();
          }))
      A(
          f(() -> {
            h();
          })) {};
}
