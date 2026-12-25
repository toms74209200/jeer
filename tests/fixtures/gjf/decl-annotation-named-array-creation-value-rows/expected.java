@Sizes(
    values = new int[] {
      minimumSize,
      1,
    })
class Sums {
  @Sizes(
      values = new int[] {
        minimumSize,
        1,
      },
      count = 2)
  int first;

  @Sizes(
      count = 2,
      values = new int[] {
        minimumSize,
        1,
      })
  int last;
}
