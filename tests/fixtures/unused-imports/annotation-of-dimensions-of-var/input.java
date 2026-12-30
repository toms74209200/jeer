import static q.D.var;

import a.B;
import a.D;
import a.M;
import a.N;

class A {
  var @N [] f = var(1);

  void f(Object o) throws Exception {
    var @N(B.c) [] x = o;
    for (var y @N [] : o) {}
    try (var @N [] z = o) {}
    switch (o) {
      case R(var<D> d) -> {}
    }
    g((var @M [] m) -> 1);
  }
}
