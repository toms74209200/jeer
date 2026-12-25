class A {
  record R(
      int
          a /* before */ @B // after
              [ /* inside */],
      int b) {}
}
