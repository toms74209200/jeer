import org.jspecify.annotations.Nullable;

enum Sums {
  @Sizes(new int[] {
    minimumSize,
    1,
  })
  FIRST;

  public @Sizes(new int[] {
    minimumSize,
    1,
  }) int afterKeyword;

  @Sizes(
      new int[] {
        minimumSize,
        1,
      },
      count = 1)
  int unnamedAmongNamed;

  @Nullable(new int[] {
        minimumSize,
        1,
      })
      Object
      field;

  @Nullable(new int[] {
        minimumSize,
        1,
      })
      Object
      method() {}

  @Nullable(new int[] {
    minimumSize,
    1,
  })
  Sums() {}

  void assign() {
    sums.@Sizes({
              minimumSize, 1,
            })
            Sum
            .part =
        1;
  }
}

@Nullable(new int[] {
  minimumSize,
  1,
})
class Annotated {}
