import a.AsDestination;
import a.AsLabel;
import a.AsSpacedLabel;
import a.BehindAnother;
import a.BehindDefinition;
import a.BehindText;
import a.InNumberBehindDefinition;
import a.InQuoted;
import a.InTitle;
import a.InTitleOnNextLine;
import a.InUnderlineBehindDefinition;
import a.NoDestinationEnd;

class A {
  /// [AsLabel]: a
  int asLabel;

  /// [ AsSpacedLabel ]: a
  int asSpacedLabel;

  /// [b]: [AsDestination]
  int asDestination;

  /// [b]: a "[InTitle]"
  int inTitle;

  /// [b]: a
  /// "[InTitleOnNextLine]"
  int inTitleOnNextLine;

  /// > [InQuoted]: a
  int inQuoted;

  /// [b]: a
  /// [BehindAnother]: a
  int behindAnother;

  /// [NoDestinationEnd]: a b
  int noDestinationEnd;

  /// a
  /// [BehindText]: a
  int behindText;

  /// [b]: a
  /// [BehindDefinition]
  int behindDefinition;

  /// [b]: a
  /// 2. [InNumberBehindDefinition]
  /// 3.  c
  int inNumberBehindDefinition;

  /// [b]: a
  /// ===
  ///     [InUnderlineBehindDefinition]
  int inUnderlineBehindDefinition;
}
