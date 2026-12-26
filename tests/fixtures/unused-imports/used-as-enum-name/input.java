import a.Empty;
import a.Fields;
import a.Local;
import a.State;
import a.Unused;
import static a.F.Inner;

interface A {
  enum State { ON }

  enum Empty {}

  enum Fields { ; int x; }

  class Unused {}

  record R(int a) {
    enum Outer {
      @X
      ON(1) {
        enum Inner { A, B; }
      };

      Outer(int a) {
        enum Local { ON, }
      }
    }
  }
}
