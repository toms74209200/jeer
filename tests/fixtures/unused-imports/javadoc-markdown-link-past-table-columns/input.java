import a.InCodeWithEscapedPipe;
import a.InCodeWithoutTable;
import a.InColumn;
import a.PastColumnsInQuote;
import a.PastColumnsOfLazyRow;
import a.PastColumnsOfWiderDelimiters;
import a.PastEscapedPipe;
import a.PastOneColumn;
import a.PastTwoColumns;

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
