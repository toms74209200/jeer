class A {
  boolean f(Object o) {
    return o instanceof R(B.@A C /* a comment
        spanning a line */ .@D E());
  }
}
