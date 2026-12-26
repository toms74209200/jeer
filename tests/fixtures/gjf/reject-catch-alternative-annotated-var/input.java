class A {
  void f() {
    try {
      a();
    } catch (B
        | @X
        var c) {
    }
  }
}
