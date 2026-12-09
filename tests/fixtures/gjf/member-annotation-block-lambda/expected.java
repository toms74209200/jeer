class T {
  @B(
      f(() -> {
        g();
      }))
  void m() {}
}
