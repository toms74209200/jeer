class C {
  void m() {
    switch (o) {
      case R(var var) -> {}
      case R(var y, var var) -> {}
    }
    b = o instanceof var.x var;
    b = o instanceof var.x(int y);
    b = o instanceof R(var var);
  }
}
