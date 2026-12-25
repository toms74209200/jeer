class A {
  class B {
    class C {
      C(
          A.B /* a */
              A.
                      /* b */ B // c
                      .this) {}
    }
  }
}
