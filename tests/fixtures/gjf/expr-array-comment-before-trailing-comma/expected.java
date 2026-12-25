class Sums {
  int[] block = {1, 2 /* two */,};
  int[] lines = {1, 2 /* two
      lines */,};
  int[] ownLine = {1, 2 /* three */,};
  int[] parameter = {
    1, 2/* last= */ ,
  };
  int[] parameterAfterBlock = {1, 2 /* two *//* last= */ ,};
  int[] space = {
    1, 2,
  };

  void run() {
    sum(new int[] {1, 2 /* two */,});
    sum(
        new int[] {
          1, 2/* last= */ ,
        });
  }
}
