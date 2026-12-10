class A {
  void f() {
    b = a instanceof @A B.C;
    b = a instanceof @A @B(1) B.C.D;
    b = a instanceof @A B.C[];
    b = a instanceof @A B.C<T>;
    b = a instanceof @A B<T>.C;
    b = a instanceof @A b.C<T>.D @B [];
    b = a instanceof @A B<T>.C<U>[];
    b = a instanceof /* c */ @A B.C;
    b =
        xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx
            instanceof
            @Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa @Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb Dddddddd.Eeeeeeeeeeeee;
    b =
        xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx
            instanceof
            @Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa dddddddd
                    .eeeeeeeeeeeee.fffffffffffffffffffff.Gggggggggggggggggggg
                [];
    b =
        xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx
            instanceof
            @Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa @Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb Dddddddd<Tttttttttt>
                    .Eeeeeeeeeeeee<
                Uuuuuuuuuuuuuu>;
    b =
        xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx
            instanceof
            @Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa @Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb Dddddddd
                    .Eeeeeeeeeeeee.Ffffffffffffffff<
                Tttttttttt>;
  }
}
