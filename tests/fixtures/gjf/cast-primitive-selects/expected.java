class A {
  void f() {
    v = (int.x) a;
    v = (int.x[]) a;
    v = (A & int.x) a;
    v = (int.x.y) a;
    v = (int.x<T>) a;
    v = (int.x<T>.y) a;
    v = (int.x<T>[]) a;
    v = (int.x[][]) a;
    v = (int.x.y[]) a;
    v = (A & int.x.y) a;
    v = (A & int.x<T>) a;
    v = (int[].x) a;
    v = (int[].x[]) a;
    v = (A[].x) a;
  }
}
