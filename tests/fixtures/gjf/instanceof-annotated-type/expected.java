class A {
  void f() {
    b = x instanceof @A B;
    b = x instanceof @A @B(1) int;
    b =
        x
            instanceof
            @Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa @Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb @Cccccccccccccccccccccc
            Dddddddd;
    b = xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx instanceof @Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa void;
  }
}
