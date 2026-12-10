class A {
  F a = (int.x a) -> {};
  F b = (int.x[] a) -> {};
  F c = (int.x.y a) -> {};
  F d = (int.x<T> a) -> {};
  F e = (int[].x a) -> {};
  F f = (A[].x a) -> {};
  F g = (int.x... a) -> {};
  F h = (int[].x... a) -> {};
  F i = (int.x a[]) -> {};
  F j = (@B int.x a) -> {};
  F k = (int.@B x a) -> {};
  F l = (final int.x a) -> {};
  F m = (int.x a, int b) -> {};
  F n = (int.x @B ... a) -> {};
  F o = (int.x @B [] a) -> {};
  F p = (int[].x @B ... a) -> {};
  F q = (int.x[] @B ... a) -> {};
}
