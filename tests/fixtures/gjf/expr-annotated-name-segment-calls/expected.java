class A {
  void f() {
    a.@A b.c();
    a.@A b.c.d();
    a.@A b.c().d();
    a.@A b.super();
    a.@A b.c.super();
    a.@A b.<T>c();
    a.@A b.c.<T>d();
    a.@A @B b.c(x, y);
    aaaaaaaaaaaaaaaaaaaaaa.@Aaaaaaaaaaaaaaa bbbbbbbbbbbbbbbbbbbbbb
        .cccccccccccccccccccc()
        .dddddddddddddddd()
        .eeeeeeee();
    aaaaaaaaaaaaaaaaaaaaaa.@Aaaaaaaaaaaaaaa bbbbbbbbbbbbbbbbbbbbbb
        .cccccccccccccccccccc.dddddddddddddddd.eeeeeeeeeee();
    aaaaaaaaaaaaaaaaaaaaaa.@Aaaaaaaaaaaaaaa bbbbbbbbbbbbbbbbbbbbbb
        .cccccccccccccccccccc(xxxxxxxxxxxxx, yyyyyyyyyyyyyyyy);
    aaaaaaaaaaaaaaaaaaaaaa.@Aaaaaaaaaaaaaaa bbbbbbbbbbbbbbbbbbbbbb
        .super(xxxxxxxxxxxxxxxxxxxxxxxxx, yyyyyyyyyyyyyyyyyyyy);
  }
}
