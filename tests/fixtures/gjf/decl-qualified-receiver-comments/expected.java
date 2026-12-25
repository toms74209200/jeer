class Outer {
  class LineBeforeDot {
    LineBeforeDot(
        Outer
            Outer // d
                    .this) {}
  }

  class LineBeforeThis {
    LineBeforeThis(
        Outer
            Outer. // d
                    this,
        int a) {}
  }

  class JavadocBeforeDot {
    JavadocBeforeDot(
        final Outer
            Outer
                    /** d */
                    .this) {}
  }

  class BlockBeforeThis {
    BlockBeforeThis(
        @X
            Outer
                Outer.
                        /* d */
                        this) {}
  }
}

class outer {
  class LineBeforeDot {
    LineBeforeDot(
        outer
            outer // d
                    .this) {}
  }

  class LineBeforeThis {
    LineBeforeThis(
        outer
            outer
                    . // d
                    this,
        int a) {}
  }

  class BlockBeforeDot {
    BlockBeforeDot(
        outer
            outer
                    /* d */
                    .this) {}
  }
}

class a {
  class LineBeforeDot {
    LineBeforeDot(
        a
            a // d
                    .this) {}
  }
}
