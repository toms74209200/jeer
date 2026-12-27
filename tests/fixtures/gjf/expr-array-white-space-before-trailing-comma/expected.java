@Sizes({
  1,
})
class Sums {
  int[] one = {
    1,
  };
  int[] two = {
    1, 2,
  };
  int[] lineBreak = {
    1, 2,
  };
  int[] tab = {
    1, 2,
  };
  int[] created =
      new int[] {
        1,
      };
  int[][] nested = {
    {1}, {2},
  };
  int[][] nestedCommas = {
    {
      1,
    },
    {
      2,
    }
  };
  Object[] calls = {
    f(1),
  };
  int[] lineComment = {
    1, 2 // two
    ,
  };
  int[] comment = {1, 2 /* two */,};
  int[] commentAfterSpaces = {1, 2 /* two */,};
  int[] commentOfTheComma = {
    1, 2/* last= */ ,
  };
  int[] commentBehindTheComma = {
    1, 2, /* two */
  };
  int[] long_ = {
    1000000000, 1000000001, 1000000002, 1000000003, 1000000004, 1000000005, 1000000006,
  };
  int[] rows = {
    1, 2,
    3, 4,
  };

  @Sizes(
      values = {
        1, 2,
      })
  int named;

  void run() {
    sum(
        new int[] {
          1, 2,
        },
        3);
  }
}
