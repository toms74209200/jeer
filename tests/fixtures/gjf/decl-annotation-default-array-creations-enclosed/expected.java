@interface Defaults {
  int[] parenthesized() default
      (new int[] {
        1, 2,
      });

  int[] cast() default
      (int[])
          new int[] {
            1, 2,
          };

  int[] conditional() default
      first
          ? new int[] {
            1, 2,
          }
          : second;

  int length() default
      new int[] {
            1, 2,
          }
          .length;

  int element() default
      new int[] {
            1, 2,
          }
          [0];
}
