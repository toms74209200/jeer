import a.B;
import a.C;
import a.D;
import a.E;
import a.F;
import a.Unused;

class A {
  Object o = (int c, int C.Unused) -> 1;
  Object p = (var c, var D.Unused.d) -> 1;

  void f(@X(() -> { try { } catch (E F.this) { } }) int c) {
    try { } catch (RuntimeException B.Unused) { }
  }

  record R(int c, int... E.Unused) { }
}
