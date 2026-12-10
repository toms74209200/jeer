class A {
  void f() {
    switch (a) {
      case int.x y -> {}
      case int.x(var y) -> {}
      case R(int.x y) -> {}
      case int.x[] y -> {}
      case int.x.y y -> {}
      case int.x<T> y -> {}
      case int.x<T>(var y) -> {}
      case int.x.y(var y) -> {}
      case R(int.x[] y) -> {}
      case R(int.x.y y) -> {}
      case R(int.x<T> y) -> {}
      case R(int.x(var z)) -> {}
      case int[].x y -> {}
      case A[].x y -> {}
      case R(int[].x y) -> {}
    }
  }
}
