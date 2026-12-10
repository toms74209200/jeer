class A {
  void f() {
    b = a instanceof B[].x;
    b = a instanceof B[].x y;
    b = a instanceof B[].x<T>;
    b = a instanceof B[].x<T>.y z;
    b = a instanceof B[]<T>;
    b = a instanceof B[]<T>.x;
    b = a instanceof B[]<T> c;
    b = a instanceof B[].x[];
    b = a instanceof B[].x[] y;
    b = a instanceof B[]<T>[] c;
    b = a instanceof B[].x(var y);
    b = a instanceof B[]<T>(var y);
    b = a instanceof @A B[].x y;
    b = a instanceof final B[].x y;
    b = a instanceof int[].x y;
    b = a instanceof B[].x.y.z;
    bbbbbbbbbbbbbbbbbbbbbbbbbbbbb =
        aaaaaaaaaaaaaaaaaaaaaaaaaaaa
            instanceof
            Bbbbbbbbbbbbbbbbbb[].xxxxxxxxxxxxxxxxxxxxxx.yyyyyyyyyyyyyyyyyyyy.zzzzzzzzzzzzzzzzz zzz;
    bbbbbbbbbbbbbbbbbbbbbbbbbbbbb =
        aaaaaaaaaaaaaaaaaaaaaaaaaaaa
            instanceof
            Bbbbbbbbbbbbbbbbbb[].xxxxxxxxxxxxxxxxxxxxxx<
                    Tttttttttttttttttttt, Uuuuuuuuuuuuuuuuuuuuuuuuu>
                .zzzzzzzzzzzzzzzzz;
    bbbbbbbbbbbbbbbbbbbbbbbbbbbbb =
        aaaaaaaaaaaaaaaaaaaaaaaaaaaa
            instanceof
            Bbbbbbbbbbbbbbbbbb[]<Tttttttttttttttttttt, Uuuuuuuuuuuuuuuuuuuuuuuuu>[] zzzzzzzzzzzzz;
    b =
        a
            instanceof
            Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb[]
                .xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx
                .yyyyyyyyyyyyyyyyyyyyyyyyyyyyyy
                .zzzzzzzzzzzzzzzzz;
    b =
        a
            instanceof
            Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb[]
                    .Xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx.Yyyyyyyyyyyyyyyyyyyyyyyyyy
                        .zzzzzzzzzzzzzzzzz
                [];
    b =
        a
            instanceof
            Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb[]<
                    Tttttttttttttttttttt, Uuuuuuuuuuuuuuuuuuuuuuuuu>
                .xxxxxxxxxxxxxxxxxxxxxxxxxxxx
                .yyyyyyyyy;
    b =
        a
            instanceof
            Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb[]
                    .xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx
                    .yyyyyyyyyyyyyyyyyyyyyyyyyyyyyy
                    .zzzzzzzzzzzzzzzzz
                zzzzzzz;
  }
}
