class C {
  void f() {
    x = new a.@A B();
    x = new @A a.B();
    x = new @A a.@B C.D(y) {};
    x = new A<T>.B();
    x = new A<T>.B<U>(y);
    x = new a.@A B<C>();
    x = new a.@A B<>();
    x = new a.B<C>.@D E<>();
    x =
        new <T>A<T>.@B C<D>(y) {
          void g() {}
        };
    x = f().new @A B<C>(y);
    x =
        new aaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbbbbbbbb.@Cccccccccccccccc
            Dddddddddddddddddddddd<
            Eeeeeeeeeeeeeeeeeeeee>(y);
    x =
        new Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa<Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb>
                .Cccccccccccccccccccccc<
            Ddddddddd>(y);
    x =
        new @Aaaaaaaaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaaaaaaaaa
            .bbbbbbbbbbbbbbbbbbbbbbbbbbbbb.Cccccccccccccccccccccc();
  }
}
