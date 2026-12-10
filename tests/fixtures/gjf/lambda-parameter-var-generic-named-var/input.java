class A {
  void m() {
    F f = (var<T> var) -> {};
    F g = (var<T>[] var) -> {};
    F h = (var<T>.x var) -> {};
    F i = (var.x[] var) -> {};
  }
}
