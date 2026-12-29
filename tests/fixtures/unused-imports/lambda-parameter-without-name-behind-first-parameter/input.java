import a.B;
import a.C;

class A {
  void f(int c, @X((, b) -> 1) int d) { }
  void g(@X((int c) -> (, b) -> 1) int d) { }
  void h(@X(new B() { void g(int d) { } int e = (, b) -> 1; }) int c) { }
}
