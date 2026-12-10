class A {
  void f() {
    b = a instanceof @A int.x;
    b = a instanceof @A @B(1) int.x.y;
    b = a instanceof @A int.x[];
    b = a instanceof @A int.x<T>.y;
    b = a instanceof @A int.@B x;
    b = a instanceof @A B @C [].x;
    b = a instanceof @A int @C [][].x;
    bbbbbbbbbbbbbbbbbbbbbbbbbbbbb =
        aaaaaaaaaaaaaaaaaaaaaaaaaaaa
            instanceof
            @Aaaaaaaaaaaaaaaaaaaa int.xxxxxxxxxxxxxxxxxxxxxx.yyyyyyyyyyyyyyyyyyyy.zzzzzzzzzzzzzzzzz;
    bbbbbbbbbbbbbbbbbbbbbbbbbbbbb =
        aaaaaaaaaaaaaaaaaaaaaaaaaaaa
            instanceof
            @Aaaaaaaaaaaaaaaaaaaa @Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb int
                .xxxxxxxxxxxxxxxxxxxxxx;
    bbbbbbbbbbbbbbbbbbbbbbbbbbbbb =
        aaaaaaaaaaaaaaaaaaaaaaaaaaaa
            instanceof
            @Aaaaaaaaaaaaaaaaaaaa Bbbbbbbbbbbbbbbbbb @Ccccccccccccccccccccc []
                .xxxxxxxxxxxxxxxxxxxxxx
                .yyyyyyyyyyyyyyyyyyyy;
  }
}
