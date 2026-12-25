class Sums {
  @Sizes(
      (new int[] {
        minimumSize, 1,
      }))
  int parenthesized;

  @Sizes(
      (int[])
          new int[] {
            minimumSize, 1,
          })
  int cast;

  @Sizes(
      SMALL
          ? new int[] {
            minimumSize, 1,
          }
          : NONE)
  int conditional;

  @Sizes({
    new int[] {
      minimumSize, 1,
    }
  })
  int listed;

  @Sizes(new int[][] {
    {
      minimumSize, 1,
    }
  })
  int nested;

  @Sizes(
      values =
          (new int[] {
            minimumSize, 1,
          }))
  int named;

  @Sizes(
      new int[] {
            minimumSize, 1,
          }
          .length)
  int selected;
}
