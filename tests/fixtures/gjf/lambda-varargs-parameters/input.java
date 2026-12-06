import org.jspecify.annotations.Nullable;

class A {
  I n = (final @Nullable String a) -> a;
  I p = (String... e) -> {};
  I q = (String @B @C ... e) -> {};
}
