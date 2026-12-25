@Sizes(new int[] {
  minimumSize,
  1,
})
class Sums {
  @Sizes(new int[] {
    123456789, 1,
  })
  int nine;

  @Sizes(new int[] {
    1234567890,
    1,
  })
  int ten;

  @Names(new String[] {
    "the first of the two long names of a sum",
    "the second of the two long names of a sum"
  })
  void names() {}

  @All({
    @Sizes(new int[] {
      minimumSize,
      1,
    }),
    @Sizes(new int[] {
      maximumSize,
      2,
    })
  })
  void nested(
      @Sizes(new int[] {
            minimumSize,
            1,
          })
          int size) {}
}
