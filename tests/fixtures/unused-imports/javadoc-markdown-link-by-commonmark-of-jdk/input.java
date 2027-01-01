import a.AfterEqualsUnderline;
import a.AfterHyphenUnderline;
import a.AfterTable;
import a.AfterTwoLines;
import a.InRow;

class A {
  /// a
  /// =--
  ///     [AfterHyphenUnderline]
  int afterHyphenUnderline;

  /// a
  /// =-=
  ///     [AfterEqualsUnderline]
  int afterEqualsUnderline;

  /// |a|
  /// |-|
  ///     [AfterTable]
  int afterTable;

  /// a
  /// |b|
  /// |-|
  ///     [AfterTwoLines]
  int afterTwoLines;

  /// |a|
  /// |-|
  /// |[InRow]|
  int inRow;
}
