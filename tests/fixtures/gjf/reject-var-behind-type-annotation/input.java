import org.jspecify.annotations.Nullable;

class A {
  void f() {
    @Nullable var x = g();
  }
}
