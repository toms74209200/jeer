class A {
  B.@C D f;

  void f() {
    B.C.@D E x;
    b = a instanceof B.@C D;
    b = a instanceof B.C.@D E;
    b = a instanceof B.@C D.E[];
    b = a instanceof B.@C D<T>;
    b = a instanceof B<T>.@C D;
    b = a instanceof B.@C D x;
    b = a instanceof B.@C D[] x;
    b = (B.@C D) a;
    b = (@A B.C) a;
    b = (@A B.@C D<T>.@E F) a;
    b = (B<T>.C<U>) a;
    b =
        xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx
            instanceof
            Bbbbbbbbbbbbbbbbbbbbb.Cccccccccccccccccccc.@Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
                Dddddddddddddddddd
                .Eeeeeeeeeeee;
    b =
        (Bbbbbbbbbbbbbbbbbbbbb.Cccccccccccccccccccc.@Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
                Dddddddddddddddddd
                .Eeeeeeeeeeee)
            xxxxxxxxxxxxxxxxxxx;
    b =
        (Bbbbbbbbbbbbbbbbbbbbb<Tttttttttttttttt>.Cccccccccccccccccccc<Uuuuuuuuuuuuuuuuuuuuuu>
                .Ddddddddddd)
            xxxxxxxxxxxxxxxxxxx;
  }
}
