class U {
  void m() {
    @B(f(() -> { g(); })) class T {}
  }
}
