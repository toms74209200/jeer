class A {
  void f(
      Object a,
      /**
       * @deprecated
       */
      int b) {
    switch (a) {
      case
          /**
           * @deprecated
           */
          B c ->
          g();
      case
          /**
           * @deprecated
           */
          C(
              /**
               * @deprecated
               */
              int c) ->
          g();
      case
          /**
           * @deprecated
           */
          _ ->
          g();
    }
    switch (b) {
      case
          /** a @deprecated */
          1, /* @deprecated */
          2 ->
          g();
      /**
       * @deprecated
       */
      case 3 -> g();
    }
  }

  record D(
      @B
          /**
           * @deprecated
           */
          int a,
      /** {@code @deprecated} */
      int b) {}
}
