class T {
  @A({
    @B, @C(1),
    @B, @C(2),
  })
  int a;

  @A(
      x = {
        {1, 2}, 3,
        {4, 5}, 6,
      })
  int b;

  @A({
    new int[] {1}, a ? b : c,
    new int[] {2}, a ? d : e,
  })
  int c;

  @A({
    @Bbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
    @Ccccccccccccccccccccccc(1),
    @D.Eeeeeeeeeeeeeeeeeeeeeeeeeeeeeee,
    @F(1)
  })
  int d;

  @A({@B, @C(1), @D.E})
  int e;

  int[] f = {
    x = 1, y = 2,
    x = 3, y = 4,
  };
  Object[] g = {
    -new int[] {1}, longFirstName, longSecondName, longThirdName, longFourthName, longFifthName,
        longH,
    -new int[] {2}, longFirstName, longSecondName, longThirdName, longFourthName, longFifthName,
        longI,
  };
}
