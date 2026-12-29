import a.B;

class A {
  void f(@X(new B() { int this = 1; void this() { this.this(); } }) A this) { }
}
