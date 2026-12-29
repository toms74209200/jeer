class A {
  void f() throws Exception {
    try (Closer x = {}) {}
    try (final Closer[] first = {openAll(), openAll()};
        var second = {
          {1}, {},
        };
        Closer third[] = {
          /* a */
          one, // b
          two
        }) {}
    try (Closer[] closers = {
      openTheFirstOfAllTheClosers(), openTheSecondOfAllTheClosers(), openTheThirdOfAllTheClosers()
    }) {
      use(closers);
    }
  }
}
