class A {
  void f() {
    x = a instanceof B<T>[]::m.n;
    x = a instanceof B<T>[]::m[0];
    x = a instanceof B<T>[]::m::n;
    x = a instanceof B<T>[]::<U>m;
    x = a instanceof B<T>[]::new;
    x = a instanceof B<T>[][]::m;
  }
}
