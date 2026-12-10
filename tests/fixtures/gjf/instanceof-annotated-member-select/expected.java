class A {
  void f() {
    b = a instanceof @A B.@C D;
    b = a instanceof @A B<T>.@C @D(1) E.F;
    b = a instanceof @A B.@C D<T>.E[];
    b = a instanceof B[].@A x;
    b = a instanceof B[].x.@A y.@B z<T>;
    b = a instanceof B[]<T>.@A x[];
    b = a instanceof B[].@A x z;
    b =
        xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx
            instanceof
            Bbbbbbbbbbbbbbbbbbbbb[].@Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa @Cccccccccccccccccccccccc
                xxxxxxxxxxxxxxx
                .yyyyyyyyyyyyyy;
    b =
        xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx
            instanceof
            @Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa Bbbbbbbbbbbbbbbbbbbbbbbbbbbb.@Cccccccccccccccccccccccc
                Ddddddddddddddddddd
                .Eeeeeeeeeeeeeee;
  }
}
