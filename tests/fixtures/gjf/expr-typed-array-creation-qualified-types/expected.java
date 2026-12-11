class C {
  void f() {
    x = new a.@A B[0];
    x = new @A a.B[] {};
    x = new a.@A B @C [0][];
    x = new A<T>.B[1];
    x = new @A int[] {1};
    x =
        new aaaaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbbbbb.@Ccccccccccccccccccccc
            Ddddddddddddddddddd[0];
  }
}
