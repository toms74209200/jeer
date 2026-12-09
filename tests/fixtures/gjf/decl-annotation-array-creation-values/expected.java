class A {
  @Values(new int[] {
    111111111, 222222222, 333333333, 444444444, 555555555, 666666666, 777777777, 8
  })
  void single() {}

  @Values(
      value = new int[] {
        111111111, 222222222, 333333333, 444444444, 555555555, 666666666, 777777777
      })
  void pair() {}

  @Values(
      first = new int[] {1, 2},
      second = new String[] {"aaaaaaaaaaaaaaaaaaaa", "bbbbbbbbbbbbbbbbbbbb"})
  void pairs() {}
}
