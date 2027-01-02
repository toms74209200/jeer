class A {
  int.x y;
  B[].c y;
  B[].@X c y;

  int.x<D>[] f() {}

  int.F c() {}

  int[].F c() {}

  int.F c, d;
  int.F[] c[], d;
  int.F @X [] c, d;
  B[].F @X [] c @Y [] = d;
  @X int.y c;
  @X B @Y [].y c;

  @X
  int.y f() {}

  <T> @X int.y f() {}

  <T> @X B[].y[] f() {}

  <T> int.@X y f() {}

  <T> @X B @Y [].y c() {}

  var[].c var;
  private static final Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa[].Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb<
          Ccccccccccccccc, Dddddddddddddd>[]
      e = f;

  int.x f()[] throws E {}

  int.x<B[].c> y = z, w;
}

interface I {
  int.x y = 1;

  B[].c f();
}

@interface J {
  int.x y() default 1;
}

enum E {
  B {
    int[].x y;
  };
  int.x y;
}

record R() {
  static B[].c y;

  int.x f() {}
}
