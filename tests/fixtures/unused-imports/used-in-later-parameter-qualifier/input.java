import a.B;
import a.C;
import a.D;
import a.E;
import a.Unused;

class A {
  void f(int a, A B.c, A d.D) {}

  A(A this, @X(new Y() { void g(int a, A E.F.g) {} }) A C.Unused.e) {}
}
