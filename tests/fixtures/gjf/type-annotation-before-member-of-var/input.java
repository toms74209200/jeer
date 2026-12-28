import org.jspecify.annotations.Nullable;

class A {
  void f() {
    @Nullable var.B x = g();
    @Nullable final var y = g();
  }
}
