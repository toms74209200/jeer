class A {
  void f() {
    try ( /* a comment
    spanning a line */ a<b> /* a comment
    spanning a line */ :: /* a comment
    spanning a line */ _) {}
  }
}
