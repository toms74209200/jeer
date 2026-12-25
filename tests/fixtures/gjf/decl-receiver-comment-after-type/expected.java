class A {
  void method(
      A // d
          this,
      int a) {}

  class Line {
    Line(
        A // d
            A // e
                .this) {}
  }

  class LineOnItsOwn {
    LineOnItsOwn(
        A
            // d
            A // e
                .this) {}
  }

  class Block {
    Block(
        A /* d */
            A // e
                    .this) {}
  }
}

class B<T> {
  class Line {
    Line(
        final B<T> // d
            B. // e
                this,
        int a) {}
  }
}
