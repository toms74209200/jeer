class Sums<
    @Sizes(new int[] {
      minimumSize, 1,
    })
    S,
    @Sizes({
      minimumSize, 1,
    })
    T> {
  List<
          @Sizes(new int[] {
            minimumSize, 1,
          })
          Sum>
      argument;
  List<
          @Sizes(
              values = {
                minimumSize, 1,
              })
          ? extends Sum>
      wildcard;
  int
          @Sizes({
            minimumSize, 1,
          })
          []
      dimension;
  int
      name
          @Sizes(new int[] {
            minimumSize, 1,
          })
          [];
  int[] sized =
      new int
          @Sizes({
            minimumSize, 1,
          })
          [2];
  sums.@Sizes({
        minimumSize, 1,
      })
      Sum
      selected;
  Object created =
      new @Sizes(new int[] {
        minimumSize, 1,
      })
      Sum();
  Object cast =
      (@Sizes({
            minimumSize, 1,
          })
          Sum)
          created;
  boolean tested =
      created
          instanceof
          @Sizes({
            minimumSize, 1,
          })
          Sum;
  boolean bound =
      created
          instanceof
          @Sizes({
                minimumSize,
                1,
              })
              Sum sum;
  Maker referenced =
      @Sizes({
            minimumSize, 1,
          })
          Sum
          ::new;
  List<
          @All(
              @Sizes({
                minimumSize,
                1,
              }))
          Sum>
      nested;

  void varargs(
      int
              @Sizes({
                minimumSize, 1,
              })
              ...
          sizes) {}

  void lambda() {
    run(
        (int
                    @Sizes({
                      minimumSize, 1,
                    })
                    ...
                sizes) -> {});
  }
}
