var() {}

void f() {
  class B {
    yield(int x) {
      g();
    }
  }
  record R(int x) {
    permits {}
  }
}

Object o =
    new B() {
      sealed() {}
    };
