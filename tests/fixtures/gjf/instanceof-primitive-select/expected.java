class A {
  void f() {
    b = a instanceof int.x;
    b = a instanceof int.x.y;
    b = a instanceof int.x[];
    b = a instanceof int.x<T>.y;
    b = a instanceof int.@A x;
    b = a instanceof int.x y;
    b = a instanceof final int.x y;
    b = a instanceof int.x(var y);
    b = a instanceof int.x[] y;
    b = a instanceof @A int.x y;
    bbbbbbbbbbbbbbbbbbbbbbbbbbbbb =
        aaaaaaaaaaaaaaaaaaaaaaaaaaaa
            instanceof int.xxxxxxxxxxxxxxxxxxxxxx.yyyyyyyyyyyyyyyyyyyy.zzzzzzzzzzzzzzzzz;
    bbbbbbbbbbbbbbbbbbbbbbbbbbbbb =
        aaaaaaaaaaaaaaaaaaaaaaaaaaaa
            instanceof int.xxxxxxxxxxxxxxxxxxxxxx.yyyyyyyyyyyyyyyyyyyy.zzzzzzzzzzzzzzzzz zzz;
    b =
        a
            instanceof
            int
                .xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx
                .yyyyyyyyyyyyyyyyyyyyyyyyyyyyyy
                .zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz
                .wwwwwwwwwwwwwww;
    b =
        a
            instanceof
            int
                    .xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx
                    .yyyyyyyyyyyyyyyyyyyyyyyyyyyyyy
                    .zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz
                    .wwwwwwwwwwwwwww
                w;
  }
}
