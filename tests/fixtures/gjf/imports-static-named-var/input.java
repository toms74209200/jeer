import static q.D.var;

import a.X;

class A {
  void f() throws Exception {
    @X var a = 1;
    for (var i = 0; ; ) {}
  }

  void g(Object o) throws Exception {
    for (var x : o.all()) {}
    try (var x = o.open()) {}
    h((var x, final var y) -> 1);
    if (o instanceof R(S(var x), var _)) {}
  }
}
