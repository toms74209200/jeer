class A {
  void f() {
    x = a instanceof B[][]<T>;
    x = a instanceof a.B[]<T>;
    x = a instanceof B[]<T>[];
    x = a instanceof B @A []<T>;
    x = a instanceof B[] @A []<T>;
    x = a instanceof B[]<@A T>;
    x = a instanceof B[]<?>;
    x = a instanceof B[]<T>.@A x;
    x = a instanceof B[]<T> @A [];
    x = a instanceof B[]<T>.x<U>[];
    x = a instanceof B[]<T>.x[]::m;
  }
}
