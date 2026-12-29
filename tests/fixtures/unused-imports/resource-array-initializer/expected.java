import a.Kept;
import a.Nested;

class A {
  void f() {
    try (Object[] x = { new Kept(), { Nested.open() } }) { }
  }
}
