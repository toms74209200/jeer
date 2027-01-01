import a.BeforeOpenDestination;
import a.BeforeOpenParenthesis;
import a.BeforeSpacedDestination;
import a.BeforeSpacedDestinationOverCode;
import a.BeforeTextBehindTitle;
import a.BehindClose;
import a.BehindEscapedImageMark;
import a.BehindImageInLink;
import a.BehindLabel;
import a.BehindLinkInBrackets;
import a.BehindSpacedDestination;
import a.InBrackets;
import a.InImage;
import a.InLink;
import a.OfEmptyLabel;

class A {
  /// [BeforeSpacedDestination](x y)
  int beforeSpacedDestination;

  /// [BeforeOpenDestination](
  int beforeOpenDestination;

  /// [BeforeOpenParenthesis](x(y)
  int beforeOpenParenthesis;

  /// [BeforeTextBehindTitle](x "y" z)
  int beforeTextBehindTitle;

  /// [BeforeSpacedDestinationOverCode](x y)
  ///
  ///     [BeforeSpacedDestinationOverCode]
  int beforeSpacedDestinationOverCode;

  /// ![[InImage]](x)
  int inImage;

  /// [[InLink]](x)
  int inLink;

  /// [x ![y](z)][BehindImageInLink]
  int behindImageInLink;

  /// [x](y [BehindSpacedDestination])
  int behindSpacedDestination;

  /// [1][BehindLabel]
  int behindLabel;

  /// [a [InBrackets] c]
  int inBrackets;

  /// [[x](y) [BehindLinkInBrackets]](z)
  int behindLinkInBrackets;

  /// [OfEmptyLabel][]
  int ofEmptyLabel;

  /// \![BehindEscapedImageMark]
  int behindEscapedImageMark;

  /// ] [BehindClose]
  int behindClose;
}
