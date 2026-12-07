class T {
  void m() {
    x = new B();
    y = new a.b.B(c);
    z = new B<>();
    w = new B<T, ? extends U[]>() {};
    v = new a.B<T>();
    u = new A<T>.B<U>();
    t = new @A @B(x) C();
    r = new @A B<T>() {};
    q = f().new B<T>();
    p = a.new B<>();
    o = a.new @A B();
    n =
        new VeryLongQualifierNumberOne.VeryLongTypeNameNumberTwo<
            VeryLongTypeArgumentNumberOne, VeryLongTypeArgumentNumberTwo>(argument);
    l =
        f()
        .new @VeryLongAnnotationNumberOne @VeryLongAnnotationNumberTwo VeryLongTypeName<
            VeryLongTypeArgument>();
  }
}
