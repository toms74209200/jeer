class A {
  void f() {
    a.@A b.@B c.d = 1;
    a.b.@A c.d = 1;
    a.@A b.c.@B d.e = 1;
    a.@A @B b.c = 1;
    a.@A(x = 1) b.c = 1;
    a.@A b.@B c[0] = 1;
    aaaaaaaaaaaaaaaaaaaaaa.@Aaaaaaaaaaaaaaa bbbbbbbbbbbbbbbbbbbbbb.@Bbbbbbbbbbbbbbbbbbbbb
            cccccccccccccccccc
            .dddddddddddddd =
        1;
    aaaaaaaaaaaaaaaaaaaaaa.@Aaaaaaaaaaaaaaa @Bbbbbbbbbbbbbbbbbbbbbbbb @Cccccccccccccccccccccc
            bbbbbbbbbbbbbbbbbbbbbb
            .dddddddddddddd =
        1;
    aaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbbbb.ccccccccccccccccccccccc.@A dddddddddddddddd
            .eeeeeeeeeeeeee =
        1;
    aaaaaaaaaaaaaaaaaaaaaa.@Aaaaaaaaaaaaa bbbbbbbbbbbbbbbbbbbbbb
                .ccccccccccccccccccc.@Bbbbbbbbbbbbbbbbbbbbb
            dddddddd
            .eeee =
        1;
  }
}
