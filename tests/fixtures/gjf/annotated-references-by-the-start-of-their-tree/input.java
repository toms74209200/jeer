class A {
  Object a = @X D<?>::m;
  Object b = (@X D<?>::m) instanceof D;
  Object c = 1 + @X D::m;
  Object d = a = @X D::m;
  Object e = !@X D::m;
  Object f = @X D<?>.E<?>::m;
  Object g = @X D @Y []::new;
  Object h = @X int @Y [][]::m;
  Object i = @X D<?>.E @Y []::m;

  void f() {
    g(
        a, @X
        super::m,
        b, 1,
        c, 2);
    g(@Xxxxxxxxxxxx D::m, bbbbbbbbb, ccccccccc, ddddddddd, eeeeeeeee, fffffffff, ggggggggg, hhhhhhhhh, iiiiii);
  }
}
