class A {
  int a =
      \u0022""
  word word word word word word word word word word word word word word word word word word word word word word word word word word """
          .length();
  String b =
      "\u0022"\u000aa"""; // cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
  String c = "\1" + "2";
  String d =
      "\08 word word word word word word word word word word word word word word word word word"
          + " word word word word word word word word word ";
  String e =
      "\uD83D\uDE00 word word word word word word word word word word word word word word word word"
          + " word word word word word word word word word word ";
  String f =
      "word word word word word word word word word word word word word word word word word word"
          + " word word word word word word word word " /* c */
          + \u0022""
  a
  """;
  String g =
      \u0022a"
          + "b"
          + x
          + "word word word word word word word word word word word word word word word word word"
          + " word word word word word word word word word ";
}
