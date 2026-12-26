import a.B;
import a.C;
import a.D;
import a.E;
import a.Unused;
import static a.F.G;

class A {
  class I {
    I(A B.this) {}

    I(A C.D.this, int a) {}

    I(@X(E.Y) A G.Unused.A.this, long a) {}
  }
}
