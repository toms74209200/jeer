class A {
  String sum =
      a
          + "A literal that is long enough to pass the column limit of one hundred columns by far,"
          + " so that it has to be wrapped";
  String lone =
      "A literal that is long enough to pass the column limit of one hundred columns by far, so"
          + " that it has to be wrapped";
  String call =
      f(
          g,
          "A literal that is long enough to pass the column limit of one hundred columns by far, so"
              + " that it has to be wrapped");
  String leaf =
      a
          + f(
              "A literal that is long enough to pass the column limit of one hundred columns by"
                  + " far, so that it has to be wrapped")
          + b;
  String product =
      a * b
          + "A literal that is long enough to pass the column limit of one hundred columns by far,"
          + " so that it has to be wrapped";
  String joined =
      "Joined, A literal that is long enough to pass the column limit of one hundred columns by"
          + " far, so that it has to be wrapped"
          + b;
  String brief =
      "short"
          + aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa;
}
