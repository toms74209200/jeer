class A {
  void f() throws Exception {
    try (A @B [] first[] = openAll();
        A @B [][] second = openAll();
        final A third[] = openAll()) {}
    for (A x @D [] : openAll()) {}
    for (A x @D [] = openAll(); ; ) {}
  }
}
