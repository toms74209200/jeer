class A {
  /// ```a&#xE000;&#xDE00;b
  /// int x = 1;
  /// ```
  void f() {}

  /// ```c&#xDE00;&amp;#xE000;d
  /// int y = 2;
  /// ```
  ///
  /// ```e&amp;#xE800;f
  /// int z = 3;
  /// ```
  void g() {}
}
