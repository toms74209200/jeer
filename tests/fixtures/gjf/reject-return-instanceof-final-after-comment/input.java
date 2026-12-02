class A {
  boolean f(Object o) {
    return o instanceof final String /* a comment
        spanning a line */ ;
  }
}
