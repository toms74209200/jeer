class A {
  /// a

  /// b
  int x;
}

class B {
  // a
  // b
  int x;
}

class C {
  /// a
  // b
  int x;
}

class D {
  /// a
  int y;

  /// b
  int x;
}

/// a
@A
/// b
class E {}

class F {
  Object o =
      f(
          /// a
          x ->
              /// b
              x);
}

enum G {
  /// a
  X()
  /// b
  ,
  Y;
}

class H {
  void f() {
    try (A a = b;
    /// a
    ) {}
  }
}
