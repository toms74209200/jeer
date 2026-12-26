package p;

import static q.D.Inner;
import static q.D.Outer;

import q.Local;
import q.State;

enum Outer implements I {
  @X
  ON(1) {
    int f() {
      return 1;
    }

    enum Inner {
      A,
      B
    }
  },
  OFF(2);

  Outer(int a) {}
}

class A {
  enum State {
    ON
  }

  enum Same {
    ON
  }

  enum Empty {}

  enum Fields {
    ;
    int x;
  }

  class Unused {}

  void f() {
    enum Local {
      ON;
      int x;
    }
  }
}
