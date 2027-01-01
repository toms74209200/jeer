import a.BehindCommentStart;
import a.BehindDestinationStart;
import a.BehindEmptyCell;
import a.BehindEscapedPipe;
import a.BehindImageStart;
import a.BehindLabelStart;
import a.BehindLinkStart;
import a.BehindTable;
import a.BehindTagStart;
import a.BehindTwoBackslashes;
import a.InHeaderBetweenBackticks;
import a.InRowBetweenBackticks;
import a.InRowOfItem;
import a.InRowWithoutPipe;

class A {
  /// | ` | [InHeaderBetweenBackticks] ` |
  /// |---|---|
  int inHeaderBetweenBackticks;

  /// | a | b |
  /// |---|---|
  /// | ` | [InRowBetweenBackticks] ` |
  int inRowBetweenBackticks;

  /// | a | b |
  /// |---|---|
  /// | ![x | ][BehindImageStart] |
  int behindImageStart;

  /// | a | b |
  /// |---|---|
  /// | [x | ]([BehindLinkStart]) |
  int behindLinkStart;

  /// | a | b |
  /// |---|---|
  /// | <a b=" | [BehindTagStart]"> |
  int behindTagStart;

  /// | a | b |
  /// |---|---|
  /// | <!-- | [BehindCommentStart] --> |
  int behindCommentStart;

  /// | a | b |
  /// |---|---|
  /// | [x](y | [BehindDestinationStart]) |
  int behindDestinationStart;

  /// | a | b |
  /// |---|---|
  /// | [x][C | [BehindLabelStart] |
  int behindLabelStart;

  /// | a |
  /// |---|
  /// | [x\|y][BehindEscapedPipe] |
  int behindEscapedPipe;

  /// | a |
  /// |---|
  /// | `x\\|` [BehindTwoBackslashes] |
  int behindTwoBackslashes;

  /// | a | b |
  /// |---|---|
  /// || [BehindEmptyCell] |
  int behindEmptyCell;

  /// | a | b |
  /// |---|---|
  /// [InRowWithoutPipe]
  int inRowWithoutPipe;

  /// - | a |
  ///   |:-:|
  ///   | [InRowOfItem] |
  int inRowOfItem;

  /// | a |
  /// |---|
  ///
  /// | x | [BehindTable] |
  int behindTable;
}
