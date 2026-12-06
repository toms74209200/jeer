import org.jspecify.annotations.Nullable;

class A {
  void f() {
    final @Nullable String a = x, b = y;
  }
}
