import a.B;
import a.C;

class A {
  /** {@link B} */
  default {
    C c = null;
  }

  static /* s */ default { }

  sealed non-sealed static { }
}
