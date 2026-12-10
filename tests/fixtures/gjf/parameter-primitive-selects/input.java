class A {
  void m(int.x a) {}

  void m(int.x[] a) {}

  void m(int.x.y a) {}

  void m(int.x<T> a) {}

  void m(int[].x a) {}

  void m(A[].x a) {}

  void m(int.x... a) {}

  void m(int.x a[]) {}

  void m(int.x this) {}

  record R(int.x a) {}

  record R(int.x[] a) {}

  record R(int.x.y a) {}

  record R(int.x<T> a) {}

  record R(int[].x a) {}

  record R(A[].x a) {}

  record R(int.x... a) {}

  record R(@B int.x a) {}

  record R(int.@B x a) {}
}
