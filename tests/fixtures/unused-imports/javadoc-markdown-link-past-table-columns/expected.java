import a.InColumn;

class A {
  /// | a |
  /// |---|
  /// | x | [PastOneColumn] |
  int pastOneColumn;

  /// | a | b |
  /// |---|---|
  /// x | y | [PastTwoColumns]
  int pastTwoColumns;

  /// | a |
  /// |---|---|
  /// | x | [PastColumnsOfWiderDelimiters] |
  int pastColumnsOfWiderDelimiters;

  /// | a |
  /// |---|
  /// | x\|y | [PastEscapedPipe] |
  int pastEscapedPipe;

  /// > | a |
  /// > |---|
  /// > | x | [PastColumnsInQuote] |
  int pastColumnsInQuote;

  /// > | a |
  /// > |---|
  /// x | [PastColumnsOfLazyRow]
  int pastColumnsOfLazyRow;

  /// | ` | [InCodeWithoutTable] ` |
  /// |---|
  int inCodeWithoutTable;

  /// | a |
  /// |---|
  /// | `x\|[InCodeWithEscapedPipe]` |
  int inCodeWithEscapedPipe;

  /// | a |
  /// |---|
  /// | [InColumn] | x |
  int inColumn;
}
