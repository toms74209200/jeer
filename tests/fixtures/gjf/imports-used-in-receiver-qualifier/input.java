package p;

import p.A.B;
import q.C;
import q.D;
import static q.E.F;
import static q.E.G;

class A {
  class B {
    class C {
      C(A.B B.this) {}

      class D {
        D(p.A.B.C C.this, int a) {}

        class F {
          F(A.B.C.D F . D.this) {}
        }

        void f(A.B.C.D this) {}
      }
    }
  }
}
