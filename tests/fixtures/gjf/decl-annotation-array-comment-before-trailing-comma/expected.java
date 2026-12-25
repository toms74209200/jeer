@Sizes({1, 2 /* two */,})
class Sums {
  @Sizes(values = {1, 2 /* two */,})
  int named;

  @Sizes({
    1, 2/* last= */ ,
  })
  int parameter;

  @Sizes(
      values = {
        1, 2/* last= */ ,
      })
  int namedParameter;
}
