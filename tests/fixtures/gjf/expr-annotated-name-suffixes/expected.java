class A {
  void f() {
    a.@A b.class.c = 1;
    a.@A b.this.c = 1;
    a.@A b.this[0] = 1;
    a.@A b.super.c = 1;
    a.@A b.super.c[0] = 1;
    a.@A b.new C();
    a.@A b.c.new C().d = 1;
    a.@A b.new C() {}.d = 1;
    a.@A b::m = 1;
    a.@A b[0]::m = 1;
    a.@A b.c::m = 1;
    a.@A b.super::m = 1;
  }
}
