@interface Defaults {
  int[] block() default /* d */ new int[] {
    1, 2,
  };

  int[] line() default // d
      new int[] {
    1, 2,
  };

  int[] sized() default /* d */ new int
      [cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc];
}
