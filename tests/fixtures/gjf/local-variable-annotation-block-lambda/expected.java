class T {
  void m() {
    @B(
        f(() -> {
          g();
        }))
    int x;
  }
}
