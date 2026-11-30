class A {
  void f() {
    try {} catch ( /* a comment
        spanning a line */ sealed e) {}
  }
}
