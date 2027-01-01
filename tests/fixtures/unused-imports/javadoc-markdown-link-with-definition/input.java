import a.BehindOpenBacktick;
import a.BetweenBackticksOfCells;
import a.DefinedAsImage;
import a.DefinedAsSecondLabel;
import a.DefinedBefore;
import a.DefinedBeforeTable;
import a.DefinedBeforeUnderline;
import a.DefinedBehind;
import a.DefinedBehindDestination;
import a.DefinedInItem;
import a.DefinedInOtherCase;
import a.DefinedInQuote;
import a.DefinedMember;
import a.DefinedMemberOverLines;
import a.DefinedOverLines;
import a.DefinedSecond;
import a.DefinedSharpß;
import a.DefinedWithDestinationBehind;
import a.DefinedWithEmptyLabel;
import a.DefinedWithSpaces;
import a.DefinedWithTitle;
import a.DefinedWithTitleBehind;

class A {
  /// [DefinedBefore]: http://x
  ///
  /// [DefinedBefore]
  int definedBefore;

  /// [DefinedBehind]
  ///
  /// [DefinedBehind]: http://x
  int definedBehind;

  /// [definedinothercase]: x
  ///
  /// [DefinedInOtherCase]
  int definedInOtherCase;

  /// [ DefinedWithSpaces ]: x
  ///
  /// [DefinedWithSpaces]
  int definedWithSpaces;

  /// [
  /// DefinedOverLines
  /// ]: x
  ///
  /// [DefinedOverLines]
  int definedOverLines;

  /// [DefinedWithTitle]: x "y"
  ///
  /// [DefinedWithTitle]
  int definedWithTitle;

  /// [DefinedWithTitleBehind]: x
  /// 'y
  /// z
  /// '
  /// [DefinedWithTitleBehind]
  int definedWithTitleBehind;

  /// [DefinedWithDestinationBehind]:
  /// x
  ///
  /// [DefinedWithDestinationBehind]
  int definedWithDestinationBehind;

  /// > [DefinedInQuote]: x
  ///
  /// [DefinedInQuote]
  int definedInQuote;

  /// [DefinedInItem]
  ///
  /// - [DefinedInItem]: x
  int definedInItem;

  /// [DefinedBeforeUnderline]: x
  /// ===
  /// [DefinedBeforeUnderline]
  int definedBeforeUnderline;

  /// [DefinedBeforeTable]: x
  /// | a |
  /// |---|
  /// | [DefinedBeforeTable] |
  int definedBeforeTable;

  /// [a]: x
  /// [DefinedSecond]: x
  ///
  /// [DefinedSecond]
  int definedSecond;

  /// [a]: x [DefinedBehindDestination]: y
  ///
  /// [DefinedBehindDestination]
  int definedBehindDestination;

  /// [DefinedMember#f(int)]: x
  ///
  /// [DefinedMember#f(int)]
  int definedMember;

  /// [DefinedMemberOverLines#f(int, int)]: x
  ///
  /// [DefinedMemberOverLines#f(int,
  /// int)]
  int definedMemberOverLines;

  /// [DefinedSharpSS]: x
  ///
  /// [DefinedSharpß]
  int definedSharpß;

  /// [DefinedAsSecondLabel]: x
  ///
  /// [a b][DefinedAsSecondLabel]
  int definedAsSecondLabel;

  /// [DefinedWithEmptyLabel]: x
  ///
  /// [DefinedWithEmptyLabel][]
  int definedWithEmptyLabel;

  /// a `
  ///
  /// [BehindOpenBacktick]: x
  ///
  /// [BehindOpenBacktick]
  int behindOpenBacktick;

  /// [BetweenBackticksOfCells]: x
  ///
  /// | ` | [BetweenBackticksOfCells] ` |
  /// |---|---|
  int betweenBackticksOfCells;

  /// [x y]: u
  ///
  /// ![x y][DefinedAsImage]
  int definedAsImage;
}
