import a.AsSecondLabel;
import a.BehindDefinedLink;
import a.BehindDefinedLinkWithEmptyLabel;
import a.BehindSeeReference;
import a.DefinedBeforeOther;
import a.DefinedInOtherText;
import a.DefinedInsideParagraph;
import a.DefinedWithBrokenTitle;
import a.DefinedWithEscapes;
import a.DefinedWithoutEnd;
import a.DefinedWithoutSpaces;
import a.InDefinedImage;
import a.OtherDefined;

class A {
  /// [a]: x
  ///
  /// [OtherDefined]
  int otherDefined;

  /// [DefinedWithoutEnd]: x y
  int definedWithoutEnd;

  /// a
  /// [DefinedInsideParagraph]: x
  int definedInsideParagraph;

  /// [DefinedBeforeOther]: y [a]: x
  ///
  /// [DefinedBeforeOther]
  int definedBeforeOther;

  /// [DefinedWithBrokenTitle]: x "y" z
  int definedWithBrokenTitle;

  /// [DefinedWithoutSpaces#f(int)]: x
  ///
  /// [DefinedWithoutSpaces#f( int )]
  int definedWithoutSpaces;

  /// [DefinedWithEscapes#f(int\[\])]: x
  ///
  /// [DefinedWithEscapes#f(int\[\])]
  int definedWithEscapes;

  /// @since [DefinedInOtherText]: x
  /// @param c [DefinedInOtherText]
  int definedInOtherText;

  /// [a]: x
  ///
  /// [a][AsSecondLabel]
  int asSecondLabel;

  /// [x y]: u
  ///
  /// [[x y]]([BehindDefinedLink])
  int behindDefinedLink;

  /// [x y]: u
  ///
  /// [[x y][]]([BehindDefinedLinkWithEmptyLabel])
  int behindDefinedLinkWithEmptyLabel;

  /// [x y]: u
  ///
  /// ![[InDefinedImage]][x y]
  int inDefinedImage;

  /// @see A [BehindSeeReference]: x
  int behindSeeReference;
}
