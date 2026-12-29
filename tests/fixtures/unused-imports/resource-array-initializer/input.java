import a.Kept;
import a.Nested;
import a.Unused;

class A {
  void f() {
    try (Object[] x = { new Kept(), { Nested.open() } }) { }
  }
}
