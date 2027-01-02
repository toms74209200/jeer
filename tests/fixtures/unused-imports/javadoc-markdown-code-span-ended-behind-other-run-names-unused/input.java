import a.BlankLineBehindNextLine;
import a.CharacterBehind;
import a.SurrogatePairBehind;

class A {
  /// a ` ``
  /// x
  ///
  /// @see ` [BlankLineBehindNextLine]
  int blankLineBehindNextLine;

  /// a ` ``x
  ///
  /// @see ` [CharacterBehind]
  int characterBehind;

  /// a ` ``😀
  ///
  /// @see ` [SurrogatePairBehind]
  int surrogatePairBehind;
}
