import a.BehindParagraph;
import a.BraceBehindDestination;
import a.BracketAlone;
import a.DestinationInAngles;
import a.EscapeAlone;
import a.EscapedLetter;
import a.EscapedNothing;
import a.EscapedParenthesis;
import a.InItem;
import a.InQuote;
import a.InSince;
import a.UsedBefore;

class A {
  /// a
  ///
  /// [BehindParagraph]: x\)
  int behindParagraph;

  /// [BraceBehindDestination]: x{
  int braceBehindDestination;

  /// [BracketAlone]\)
  int bracketAlone;

  /// [DestinationInAngles]: <x>\)
  int destinationInAngles;

  /// [EscapeAlone]: \)
  int escapeAlone;

  /// [EscapedLetter]: x\a
  int escapedLetter;

  /// [EscapedNothing]: x\
  int escapedNothing;

  /// [EscapedParenthesis]: x\)
  int escapedParenthesis;

  /// - [InItem]: x\)
  int inItem;

  /// > [InQuote]: x\)
  int inQuote;

  /// @since [InSince]: x\)
  int inSince;

  /// [UsedBefore]
  ///
  /// [UsedBefore]: x\)
  int usedBefore;
}
