class A {
  A() {
    this:
    this();
  }

  static {
    this:
    {
      a();
    }
  }

  void f(
      @X(
              () -> {
                this:
                a();
                a:
                this:
                b();
              })
          int c) {
    this:
    a();
    this /* c */: /* d */
    b();
    this:
    while (true) {
      break;
    }
    if (c)
      this:
      a();
    else
      this:
      this:
      b();
    switch (c) {
      case 1:
        this:
        a();
      default:
        this:
        this.a = 1;
    }
    Runnable r =
        () -> {
          this: // e
          a();
        };
  }
}
