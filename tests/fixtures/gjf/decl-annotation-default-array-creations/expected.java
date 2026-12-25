@interface Defaults {
  int[] trailing() default new int[] {
    1, 2,
  };

  int[] rows() default new int[] {
    alphaAlphaAlpha, 1,
  };

  int[][] nested() default new int[][] {
    {
      1, 2,
    }
  };

  int[] wide() default new int[] {
    aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
  };

  int[] sized() default new int
      [cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc];

  int[] shorter() default new int[] {1, 2};
}
