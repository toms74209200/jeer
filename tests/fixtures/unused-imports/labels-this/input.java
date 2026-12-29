import a.B;
import a.C;

class A {
  void f(@X(() -> { this: a(); }) int c) {
    this: B.a();
    \u0074his: b();
  }
}
