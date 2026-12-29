class A {
  Object o = (var @B ... var) -> 1;
  Object p = (int y, var @B ... var) -> 1;
  Object q = (final var @B ... var) -> 1;
  Object r = (@C var @B @C ... var) -> 1;
  Object s = (var[] @B ... var) -> 1;
  Object t =
      foo(
          aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
          (int bbbbbbbbbbbbbbbbbbbbbbbbbbbb,
              var @Annotation(value = "cccccccccccccccc", other = 1) @B ... var) -> {
            return 1;
          });
}
