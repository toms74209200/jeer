class A {
  void f() {
    b = a instanceof @A B[];
    b = a instanceof @A int @B [][];
    b = a instanceof @A B<T>;
    b = a instanceof @A @B(1) B<T, ? extends U>[][];
    b = a instanceof /* c */ @A B[];
    b =
        xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx
            instanceof
            @Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa @Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb @Cccccccccccccccccccccc
                Dddddddd[];
    b =
        xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx
            instanceof
            @Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa @Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb @Cccccccccccccccccccccc
                Dddddddd<
                T>;
    b =
        xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx
            instanceof
            @Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa @Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb @Cccccccccccccccccccccc
                int[];
    b =
        xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx
            instanceof
            @Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa @Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb @Cccccccccccccccccccccc
                    Dddddddd<
                    T>
                [];
  }
}
