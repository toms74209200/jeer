class A {
  void f() throws Exception {
    try (A first = open(); A @B [] second [] @D [] = openAll()) {
      first.close();
    }
  }
}
