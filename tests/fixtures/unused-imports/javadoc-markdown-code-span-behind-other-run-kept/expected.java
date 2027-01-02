import a.BlankLineSkipped;
import a.BreakSkipped;
import a.InlineTagBehind;
import a.ItemSkipped;
import a.LongerFirstRun;
import a.NextLineOfParagraph;

class A {
  /// a ` ``
  ///
  /// @see ` [BlankLineSkipped]
  int blankLineSkipped;

  /// a ` ``
  /// * * *
  /// @see ` [BreakSkipped]
  int breakSkipped;

  /// a ` ``
  ///
  /// @see ` {@link InlineTagBehind}
  int inlineTagBehind;

  /// a ` ``
  /// - @see ` [ItemSkipped]
  int itemSkipped;

  /// a `` `
  ///
  /// @see `` [LongerFirstRun]
  int longerFirstRun;

  /// a ` ``
  /// @see ` [NextLineOfParagraph]
  int nextLineOfParagraph;
}
