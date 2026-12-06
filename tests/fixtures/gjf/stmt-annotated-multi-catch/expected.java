class A {
  void f() {
    try {
      g();
    } catch (@A E | F e) {
      h();
    }
  }
}
